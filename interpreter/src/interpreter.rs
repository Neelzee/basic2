use crate::{
    common::utils::{dispatch_type, infer_applied_type, infer_type, nil, subst_self},
    interpreter::{
        gst::{Frame, GlobalSymbolTable, MethodImpl, lookup_native_method},
        gstate::{Completion, IE, IR},
        interpret_when::interpret_when,
        module_source::ModuleSource,
    },
};
use common::{
    ToB2,
    consts::{
        pstms::{IMPORT_PARENT_KW, MODULE_PATH_KW},
        skills::{INDEX_METHOD_SKILL_KW, INDEX_SKILL_KW},
    },
    identifier::{Identifier, Path, Reference},
    spanned::Spanned,
    types::{GenericArg, MonoType, PolyType, Type},
};
use parser::{
    common::{B2Op, B2OpInner, binop::BinOp, postfix::Postfix, primitive::Primitive, uniop::UniOp},
    pexpr::PExpr,
    pmod::PModule,
    pstmt::{
        Import, ImportItem, ImportKind, PStmt,
        decls::{
            Decl::{self, FnDecl},
            variants::{
                EnumDeclaration, FunctionDeclaration, ListUnpacking, StructDeclaration,
                StructUnpacking, TraitDecl, TupleUnpacking, TypeAlias, VariableDeclaration,
                VariableDeclarationAssignment,
            },
        },
        impls::{FunctionImplementation, Impl, TraitImpl},
        when_match::WhenMatch,
    },
    ptypes::TypeParser,
    utils::{Input, convert_error, error_offset},
};
use std::{
    collections::HashMap,
    fs::File,
    path::{Component, Path as FsPath, PathBuf},
};

pub mod gst;
pub mod gstate;
pub mod interpret_when;
pub mod module_source;
pub mod native;
pub mod resolve;
pub mod skills;
pub mod unify;

const DEFAULT_MAX_CALL_DEPTH: usize = 1_000;
pub const MAX_CALL_DEPTH_VAR: &str = "B2_MAX_CALL_DEPTH";
const STACK_BASE_BYTES: usize = 16 * 1024 * 1024;

#[cfg(debug_assertions)]
const STACK_PER_CALL_BYTES: usize = 256 * 1024;
#[cfg(not(debug_assertions))]
const STACK_PER_CALL_BYTES: usize = 64 * 1024;

fn read_max_call_depth() -> Result<usize, String> {
    match std::env::var(MAX_CALL_DEPTH_VAR) {
        Err(std::env::VarError::NotPresent) => Ok(DEFAULT_MAX_CALL_DEPTH),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(format!("{MAX_CALL_DEPTH_VAR} is not valid unicode"))
        }
        Ok(raw) => raw
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|depth| *depth > 0)
            .ok_or_else(|| format!("{MAX_CALL_DEPTH_VAR} must be a positive integer, got {raw:?}")),
    }
}

pub fn max_call_depth() -> usize {
    static DEPTH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *DEPTH.get_or_init(|| {
        read_max_call_depth().unwrap_or_else(|err| {
            eprintln!("[Error]: {err}");
            std::process::exit(1);
        })
    })
}

pub fn with_big_stack<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    let depth = max_call_depth();
    let stack = STACK_BASE_BYTES.saturating_add(depth.saturating_mul(STACK_PER_CALL_BYTES));
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(s, f)
            .unwrap_or_else(|err| {
                eprintln!(
                    "[Error]: could not allocate a {} MiB stack for {MAX_CALL_DEPTH_VAR}={depth}: {err}",
                    stack >> 20
                );
                std::process::exit(1);
            })
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

pub fn run_block<'a>(
    mut gst: GlobalSymbolTable<'a>,
    body: Vec<PStmt<'a>>,
) -> IR<'a, Completion<'a>> {
    let mut val = nil();
    for stmt in body {
        match interpret(gst, stmt) {
            IR::Ok { gst: g, val: v } if v.is_normal() => {
                gst = g;
                val = v;
            }
            other => return other,
        }
    }
    IR::Ok { gst, val }
}

pub fn interpret<'a>(gst: GlobalSymbolTable<'a>, stmt: PStmt<'a>) -> IR<'a, Completion<'a>> {
    match stmt {
        PStmt::Decl(dcl) => interpret_decl(gst, dcl).map(|_| nil()),
        PStmt::Impl(ipl) => interpret_impl(gst, ipl).map(|_| nil()),
        PStmt::Import(import) => import_module(gst, import),
        PStmt::Export(export) => match gst.queue_exports(export.items) {
            Ok(gst) => IR::Ok { gst, val: nil() },
            Err(err) => IR::Err(err),
        },
        PStmt::VariableReassignment {
            ident: identifier,
            reassignment: None,
            new_value,
        } => match reassign(
            gst,
            identifier.node,
            VariableDeclarationAssignment {
                identifier,
                variable_type: None,
                value: new_value,
            },
        ) {
            Ok(gst) => IR::Ok { gst, val: nil() },
            Err(e) => IR::Err(e),
        },
        PStmt::VariableReassignment {
            ident: identifier,
            reassignment: Some(op),
            new_value,
        } => {
            match eval_operation(
                &gst,
                Spanned::new(
                    op.span,
                    B2Op::binary(PExpr::Variable(identifier.node), op.node, new_value.node),
                ),
            ) {
                Ok(new_value) => match reassign(
                    gst,
                    identifier.node,
                    VariableDeclarationAssignment {
                        identifier,
                        variable_type: None,
                        value: new_value,
                    },
                ) {
                    Ok(gst) => IR::Ok { gst, val: nil() },
                    Err(e) => IR::Err(e),
                },
                Err(e) => IR::Err(e),
            }
        }
        PStmt::ListReassignment {
            ident,
            indices,
            reassignment,
            new_value,
        } => match write_list_element(&gst, &ident, indices, reassignment, new_value) {
            Ok(value) => match reassign(
                gst,
                ident.node,
                VariableDeclarationAssignment {
                    identifier: ident,
                    variable_type: None,
                    value,
                },
            ) {
                Ok(gst) => IR::Ok { gst, val: nil() },
                Err(e) => IR::Err(e),
            },
            Err(e) => IR::Err(e),
        },
        PStmt::If { condition, body } => match eval_expr(&gst, condition) {
            Ok(Spanned {
                node: PExpr::Literal(Primitive::Bool(b)),
                ..
            }) if b => IR::Ok { gst, val: nil() }.scope(|(gst, _)| run_block(gst, body)),
            Ok(Spanned {
                node: PExpr::Literal(Primitive::Bool(_)),
                ..
            }) => IR::Ok { gst, val: nil() },
            Ok(v) => IR::Err(IE::ExpectedBoolGot(v)),
            Err(err) => IR::Err(err),
        },
        PStmt::While { condition, body } => {
            IR::Ok { gst, val: nil() }.scope(|(gst, _)| interpret_while(gst, condition, body))
        }
        PStmt::Block { body } => IR::Ok { gst, val: nil() }.scope(|(gst, _)| run_block(gst, body)),
        PStmt::MethodInvocation {
            ident,
            arguments,
            receiver,
            skill,
        } => match call_method_on(&gst, ident, arguments, receiver, skill) {
            Ok(val) => IR::Ok {
                gst,
                val: Completion::Normal(val),
            },
            Err(e) => IR::Err(e),
        },
        PStmt::FunctionInvocation { ident, arguments } => {
            match call_function(&gst, ident, arguments) {
                Ok(val) => IR::Ok {
                    gst,
                    val: Completion::Normal(val),
                },
                Err(e) => IR::Err(e),
            }
        }

        PStmt::Break => IR::Ok {
            gst,
            val: Completion::Break,
        },
        PStmt::Continue => IR::Ok {
            gst,
            val: Completion::Continue,
        },
        PStmt::Return { value } => match eval_expr(&gst, value.unwrap_or_default()) {
            Ok(v) => IR::Ok {
                gst,
                val: Completion::Return(v),
            },
            Err(e) => IR::Err(e),
        },
        PStmt::For {
            start_stmt,
            condition,
            incrementer,
            body,
        } => IR::Ok { gst, val: nil() }.scope(|(gst, _)| {
            let ident = start_stmt.identifier.node;
            match assign(gst, ident, start_stmt) {
                Ok(gst) => interpret_for(gst, ident, incrementer, condition, body),
                Err(e) => IR::Err(e),
            }
        }),
        PStmt::StructFieldReassignment {
            ident,
            field,
            reassignment,
            new_value,
        } => match gst.lookup_var(ident.node) {
            Some(VariableDeclarationAssignment {
                value:
                    Spanned {
                        span: struct_span,
                        node:
                            PExpr::Struct {
                                ident: struct_ident,
                                field_implementations,
                                ..
                            },
                    },
                ..
            }) => match gst.lookup_struct_decl(struct_ident.node) {
                Some(decl) => {
                    if let Some(field_type) = decl.fields.get(&field) {
                        let new_value = match eval_expr(&gst, new_value) {
                            Ok(value) => value,
                            Err(e) => return IR::Err(e),
                        };
                        let actual = infer_applied_type(&gst, &new_value.node);
                        let fits = unify::unify(
                            &gst,
                            &decl.generics,
                            &field_type.node,
                            &actual,
                            &mut unify::Bindings::new(),
                        )
                        .is_ok();
                        if !fits {
                            return IR::Err(IE::VariableTypeMismatch {
                                variable: field,
                                expected_type: field_type.node.clone(),
                                actual: Spanned::new(new_value.span.clone(), actual),
                            });
                        }
                        let mut field_implementations = field_implementations.clone();
                        field_implementations.insert(field, new_value);
                        IR::Ok {
                            gst: gst.clone().insert_var_ass(
                                ident.node,
                                VariableDeclarationAssignment {
                                    identifier: ident,
                                    variable_type: Some(Spanned::empty(Type::r#struct(
                                        Spanned::new(struct_ident.span.clone(), decl.canonical()),
                                    ))),
                                    value: Spanned {
                                        span: struct_span.clone(),
                                        node: PExpr::Struct {
                                            ident: struct_ident.clone(),
                                            field_implementations,
                                        },
                                    },
                                },
                            ),
                            val: nil(),
                        }
                    } else {
                        IR::Err(IE::StructAccessingOnNonExistingField { ident, field })
                    }
                }
                None => IR::Err(IE::StructAccessingOnNonExistingStruct { ident, field }),
            },
            Some(_) => todo!("Catch on non-struct?"),
            None => IR::Err(IE::MissingVariableDeclaration(ident)),
        },
        PStmt::WhenStatement { expr, branches } => interpret_when(gst, expr, branches),
        PStmt::ByInstinct => IR::Err(IE::ByInstinctOutsideImpl),
    }
}

pub enum LoopStep {
    Next,
    Exit,
}

fn loop_body<'a>(
    gst: GlobalSymbolTable<'a>,
    body: &[PStmt<'a>],
) -> Result<(GlobalSymbolTable<'a>, LoopStep), IR<'a, Completion<'a>>> {
    match (IR::Ok { gst, val: nil() }).scope(|(g, _)| run_block(g, body.to_vec())) {
        IR::Ok {
            gst,
            val: Completion::Break,
        } => Ok((gst, LoopStep::Exit)),
        IR::Ok {
            gst,
            val: Completion::Normal(_) | Completion::Continue,
        } => Ok((gst, LoopStep::Next)),
        other => Err(other),
    }
}

fn eval_cond<'a>(gst: &GlobalSymbolTable<'a>, cond: &Spanned<PExpr<'a>>) -> Result<bool, IE<'a>> {
    match eval_expr(gst, cond.clone())? {
        Spanned {
            node: PExpr::Literal(Primitive::Bool(b)),
            ..
        } => Ok(b),
        v => Err(IE::ExpectedBoolGot(v)),
    }
}

fn interpret_for<'a>(
    mut gst: GlobalSymbolTable<'a>,
    ident: &'a str,
    incrementer: VariableDeclarationAssignment<'a>,
    condition: Spanned<PExpr<'a>>,
    body: Vec<PStmt<'a>>,
) -> IR<'a, Completion<'a>> {
    loop {
        match eval_cond(&gst, &condition) {
            Ok(true) => {}
            Ok(false) => return IR::Ok { gst, val: nil() },
            Err(e) => return IR::Err(e),
        }
        match loop_body(gst, &body) {
            Ok((g, LoopStep::Next)) => match reassign(g, ident, incrementer.clone()) {
                Ok(g) => gst = g,
                Err(e) => return IR::Err(e),
            },
            Ok((g, LoopStep::Exit)) => return IR::Ok { gst: g, val: nil() },
            Err(early) => return early,
        }
    }
}

fn interpret_while<'a>(
    mut gst: GlobalSymbolTable<'a>,
    condition: Spanned<PExpr<'a>>,
    body: Vec<PStmt<'a>>,
) -> IR<'a, Completion<'a>> {
    loop {
        match eval_cond(&gst, &condition) {
            Ok(true) => {}
            Ok(false) => return IR::Ok { gst, val: nil() },
            Err(e) => return IR::Err(e),
        }
        match loop_body(gst, &body) {
            Ok((g, LoopStep::Next)) => gst = g,
            Ok((g, LoopStep::Exit)) => return IR::Ok { gst: g, val: nil() },
            Err(early) => return early,
        }
    }
}

pub fn interpret_decl<'a>(gst: GlobalSymbolTable<'a>, dcl: Decl<'a>) -> IR<'a, ()> {
    let dcl = match resolve::resolve_decl(&gst, dcl) {
        Ok(dcl) => dcl,
        Err(e) => return IR::Err(e),
    };
    match dcl {
        Decl::VarDecl(var) => IR::Ok {
            gst: gst.insert_var(var.identifier.node, var),
            val: (),
        },

        Decl::LstUnpk(ListUnpacking {
            identifiers,
            remainder,
            value,
        }) => match unpack_expr(&gst, value) {
            Ok(exprs) => {
                let ident_count = identifiers.len();
                let expr_count = exprs.len();
                if ident_count < expr_count {
                    return IR::Err(IE::UnpackingCountMissmatch {
                        ident_count,
                        expr_count,
                    });
                }
                match remainder {
                    Some(ident) => IR::Ok {
                        gst: identifiers
                            .into_iter()
                            .zip(exprs.clone().into_iter().take(ident_count).into_iter())
                            .fold(gst, |gst_prime, (identifier, value)| {
                                gst_prime.insert_var_ass(
                                    identifier.node,
                                    VariableDeclarationAssignment {
                                        identifier,
                                        variable_type: None,
                                        value,
                                    },
                                )
                            })
                            .insert_var_ass(
                                ident.node,
                                VariableDeclarationAssignment {
                                    identifier: ident,
                                    variable_type: None,
                                    value: Spanned::empty(PExpr::List(
                                        exprs.into_iter().skip(ident_count).collect(),
                                    )),
                                },
                            ),
                        val: (),
                    },
                    None => IR::Ok {
                        gst: identifiers.into_iter().zip(exprs.into_iter()).fold(
                            gst,
                            |gst_prime, (i, v)| {
                                gst_prime.insert_var_ass(
                                    i.node,
                                    VariableDeclarationAssignment {
                                        identifier: i,
                                        variable_type: None,
                                        value: v,
                                    },
                                )
                            },
                        ),
                        val: (),
                    },
                }
            }
            Err(err) => IR::Err(err),
        },
        Decl::TupUnpk(TupleUnpacking { identifiers, value }) => match unpack_expr(&gst, value) {
            Ok(exprs) => {
                let ident_count = identifiers.len();
                let expr_count = exprs.len();
                if ident_count < expr_count {
                    IR::Err(IE::UnpackingCountMissmatch {
                        ident_count,
                        expr_count,
                    })
                } else {
                    IR::Ok {
                        gst: identifiers.into_iter().zip(exprs.into_iter()).fold(
                            gst,
                            |gst_prime, (i, v)| {
                                gst_prime.insert_var_ass(
                                    i.node,
                                    VariableDeclarationAssignment {
                                        identifier: i,
                                        variable_type: None,
                                        value: v,
                                    },
                                )
                            },
                        ),
                        val: (),
                    }
                }
            }
            Err(err) => IR::Err(err),
        },
        Decl::StrUnpk(StructUnpacking { identifiers, value }) => match eval_expr(&gst, value) {
            Ok(Spanned {
                node:
                    PExpr::Struct {
                        ident: identifier,
                        field_implementations,
                    },
                ..
            }) => {
                let mut gst = gst;
                for (var_id, field_key) in identifiers {
                    match field_implementations.get(&field_key) {
                        Some(field_val) => {
                            let ident = var_id.unwrap_or_else(|| field_key.clone());
                            gst = gst.insert_var_ass(
                                ident.node,
                                VariableDeclarationAssignment {
                                    identifier: ident,
                                    variable_type: None,
                                    value: field_val.clone(),
                                },
                            )
                        }
                        None => {
                            return IR::Err(IE::StructAccessingOnNonExistingField {
                                ident: identifier.bare(),
                                field: field_key,
                            });
                        }
                    }
                }
                IR::Ok { gst, val: () }
            }
            Ok(expr) => IR::Err(IE::UnpackingNonUnpackableValue(expr)),
            Err(err) => IR::Err(err),
                
        },
        Decl::VarDeclAss(vda) => match assign(gst, vda.identifier.node, vda) {
            Ok(gst) => IR::Ok { gst, val: () },
            Err(e) => IR::Err(e),
        },
        Decl::FnDecl(fdd) => IR::Ok {
            gst: gst.insert_fn_decl(fdd.identifier.node, fdd),
            val: (),
        },
        Decl::StructDecl(sdl) => IR::Ok {
            gst: gst.insert_struct_decl(sdl.identifier.node, sdl),
            val: (),
        },
        Decl::TypeDecl(tal) => IR::Ok {
            gst: gst.insert_type_decl(tal.identifier.node, tal),
            val: (),
        },
        Decl::TraitDecl(tdl) => IR::Ok {
            gst: gst.insert_trait_decl(tdl.identifier.node, tdl),
            val: (),
        },
        Decl::EnumDecl(edl) => IR::Ok {
            gst: gst.insert_enum_decl(edl.identifier.node, edl),
            val: (),
        },
        Decl::NativeDecl(decl) => match native::lookup_native(decl.identifier.node) {
            Some(f) => {
                let ident = decl.identifier.node;
                IR::Ok {
                    gst: gst.insert_fn_decl(ident, decl).insert_native_fn(ident, f),
                    val: (),
                }
            }
            None => IR::Err(IE::UnknownNativeFunction(decl.identifier)),
        },
    }
}

pub fn interpret_impl<'a>(gst: GlobalSymbolTable<'a>, ipl: Impl<'a>) -> IR<'a, ()> {
    let ipl = match resolve::resolve_impl(&gst, ipl) {
        Ok(ipl) => ipl,
        Err(e) => return IR::Err(e),
    };
    match ipl {
        Impl::FnImpl(FunctionImplementation {
            identifier,
            parameters,
            body,
            module,
            scope,
        }) => match gst.lookup_fn_decl(identifier.node) {
            Some(decl) => {
                let args = decl.parameters.len();
                let pars = parameters.len();
                if pars != args {
                    return IR::Err(IE::FnErrArgumentMissMatch(identifier, pars, args));
                }
                let ident = identifier.node;
                IR::Ok {
                    gst: gst.insert_fn_impl(
                        ident,
                        FunctionImplementation {
                            identifier,
                            parameters,
                            body,
                            module,
                            scope,
                        },
                    ),
                    val: (),
                }
            }
            None => IR::Err(IE::FnErrMissingDeclaration(identifier)),
        },
        Impl::TraitImpl(til) => {
            let decl = match gst.lookup_trait_decl(til.skill_identifier.node) {
                Some(decl) => decl.clone(),
                None => {
                    return IR::Err(IE::TraitErrMissingDeclaration {
                        r#type: til.type_identifier,
                        skill: til.skill_identifier,
                    });
                }
            };
            let skill = decl.canonical();
            let declared = til.type_identifier.node.clone();
            let ty = bare_type(&gst, &declared);
            for prerequisite in &decl.prerequisites {
                if !type_knows_skill(&gst, &ty, prerequisite.node) {
                    return IR::Err(IE::MissingPrerequisite {
                        r#type: til.type_identifier,
                        skill: til.skill_identifier,
                        prerequisite: prerequisite.clone(),
                    });
                }
            }
            let mut g = gst;
            let bounds: Vec<Option<&str>> = match &declared {
                Type::Mono(MonoType::TypeVarGen { generics, .. }) => generics
                    .iter()
                    .map(|arg| arg.bound.as_ref().map(|bound| bound.node))
                    .collect(),
                _ => til
                    .head_bounds
                    .iter()
                    .map(|bound| bound.as_ref().map(|bound| bound.node))
                    .collect(),
            };
            if bounds.iter().any(Option::is_some) {
                g = g.insert_impl_bounds((skill, ty.clone()), bounds);
            }
            let mut implemented: Vec<&str> = vec![];
            for stmt in til.body {
                let PStmt::Impl(Impl::FnImpl(f)) = stmt else {
                    continue;
                };
                let method = f.identifier.node;
                if !decl.decls.iter().any(|d| d.0.node == method) {
                    return IR::Err(IE::TraitErrUnknownMethod {
                        skill: til.skill_identifier,
                        method: f.identifier,
                    });
                }
                let key = (skill, method, ty.clone());
                let imp = if f.is_native() {
                    match lookup_native_method(&g, key.clone()) {
                        Some(imp) => {
                            if let Err(e) = check_instinct_payloads(&g, &declared, skill, method) {
                                return IR::Err(e);
                            }
                            imp
                        }
                        None => {
                            return IR::Err(IE::NoNativeImplementation {
                                r#type: til.type_identifier,
                                skill: til.skill_identifier,
                                method: f.identifier,
                            });
                        }
                    }
                } else {
                    MethodImpl::Source(FunctionImplementation {
                        module: f.module.or(g.current_module()),
                        scope: g.decl_scope(),
                        ..f
                    })
                };
                implemented.push(method);
                g = g.insert_method_impl(key, imp);
            }
            for d in &decl.decls {
                if implemented.contains(&d.0.node) {
                    continue;
                }
                // Not implemented by the type: fall back on the skill's own default
                if let Some((identifier, parameters, body)) =
                    decl.impls.iter().find(|i| i.0.node == d.0.node)
                {
                    let default = FunctionImplementation {
                        identifier: identifier.clone(),
                        parameters: parameters.clone(),
                        body: body.clone(),
                        module: skill.module,
                        scope: g.decl_scope(),
                    };
                    g = g.insert_method_impl(
                        (skill, d.0.node, ty.clone()),
                        MethodImpl::Source(default),
                    );
                } else {
                    return IR::Err(IE::TraitErrMissingMethod {
                        r#type: til.type_identifier,
                        skill: til.skill_identifier,
                        method: d.0.clone(),
                    });
                }
            }
            IR::Ok { gst: g, val: () }
        }
    }
}

pub fn impl_bounds_hold<'a>(
    gst: &GlobalSymbolTable<'a>,
    skill: Identifier<'a>,
    ty: &Type<'a>,
) -> bool {
    if let Type::Poly(PolyType::List(elem)) = ty {
        let Some(bounds) = gst.lookup_impl_bounds((skill, ty.clone().dispatch_key())) else {
            return true;
        };
        return match bounds.first().copied().flatten() {
            Some(bound) => {
                matches!(elem.node, Type::Mono(MonoType::Wildcard))
                    || knows_skill(gst, &elem.node, bound)
            }
            None => true,
        };
    }
    if let Type::Poly(PolyType::Tuple { fst, snd }) = ty {
        let Some(bounds) = gst.lookup_impl_bounds((skill, ty.clone().dispatch_key())) else {
            return true;
        };
        return [fst, snd]
            .into_iter()
            .zip(bounds)
            .all(|(part, bound)| match bound {
                Some(bound) => {
                    matches!(part.node, Type::Mono(MonoType::Wildcard))
                        || knows_skill(gst, &part.node, bound)
                }
                None => true,
            });
    }
    let Type::Mono(MonoType::TypeVarGen { ident, generics }) = ty else {
        return true;
    };
    let key = Type::enum_type(ident.identifier());
    let Some(bounds) = gst.lookup_impl_bounds((skill, key)) else {
        return true;
    };
    generics.iter().zip(bounds).all(|(arg, bound)| match bound {
        Some(bound) => {
            matches!(arg.ty.node, Type::Mono(MonoType::Wildcard))
                || knows_skill(gst, &arg.ty.node, bound)
        }
        None => true,
    })
}

pub fn knows_skill<'a>(gst: &GlobalSymbolTable<'a>, ty: &Type<'a>, skill: &'a str) -> bool {
    match gst.lookup_bound_decl(skill) {
        Some(decl) => {
            type_knows_skill(gst, &unify::skill_key(ty), skill)
                && impl_bounds_hold(gst, decl.canonical(), ty)
        }
        None => false,
    }
}

fn type_knows_skill<'a>(gst: &GlobalSymbolTable<'a>, ty: &Type<'a>, skill: &'a str) -> bool {
    match gst.lookup_bound_decl(skill) {
        Some(decl) => decl.decls.iter().all(|d| {
            gst.lookup_method_impl((decl.canonical(), d.0.node, ty.clone()))
                .is_some()
        }),
        None => false,
    }
}

fn bare_type<'a>(gst: &GlobalSymbolTable<'a>, ty: &Type<'a>) -> Type<'a> {
    match ty {
        Type::Mono(MonoType::TypeVarGen { ident, .. }) => {
            match gst.lookup_struct_decl(ident.node) {
                Some(_) => Type::r#struct(ident.identifier()),
                None => Type::enum_type(ident.identifier()),
            }
        }
        other => other.clone().dispatch_key(),
    }
}

fn check_instinct_payloads<'a>(
    gst: &GlobalSymbolTable<'a>,
    declared: &Type<'a>,
    skill: Identifier<'a>,
    method: &'a str,
) -> Result<(), IE<'a>> {
    let (ident, bounds) = match declared {
        Type::Mono(MonoType::EnumType(ident)) => (ident.clone(), [].as_slice()),
        Type::Mono(MonoType::TypeVarGen { ident, generics }) => {
            (ident.identifier(), generics.as_slice())
        }
        _ => return Ok(()),
    };
    let Some(decl) = gst.lookup_enum_decl(ident.node) else {
        return Ok(());
    };
    let bare = bare_type(gst, declared);
    for (_, payloads) in &decl.enumerations {
        for payload in payloads {
            if payload.node == bare || payload.node == Type::Mono(MonoType::SelfType) {
                continue;
            }
            if let Type::Mono(MonoType::TypeVarGen { ident: inner, .. }) = &payload.node {
                if inner.node.identifier() == ident.node {
                    continue;
                }
            }
            let covered = match &payload.node {
                Type::Mono(MonoType::Generic(parameter)) => decl
                    .generics
                    .iter()
                    .position(|(name, _)| name.node == parameter.node)
                    .map(|position| {
                        bounds
                            .get(position)
                            .and_then(|arg| arg.bound.as_ref())
                            .is_some_and(|bound| {
                                gst.canonical(Path::new(bound.node)) == skill
                                    || gst.lookup_bound_decl(bound.node).map(TraitDecl::canonical)
                                        == Some(skill)
                            })
                    }),
                _ => None,
            }
            .unwrap_or_else(|| {
                gst.lookup_method_impl((skill, method, payload.node.clone()))
                    .is_some()
            });
            if !covered {
                return Err(IE::InstinctPayloadMissingSkill {
                    r#enum: Spanned::new(ident.span.clone(), ident.node.ident),
                    payload: payload.clone(),
                    skill: Spanned::empty(skill.ident),
                    method: Spanned::empty(method),
                });
            }
        }
    }
    Ok(())
}

pub fn import_module<'a>(gst: GlobalSymbolTable<'a>, import: Import<'a>) -> IR<'a, Completion<'a>> {
    match run_import(gst, import) {
        Ok(gst) => IR::Ok { gst, val: nil() },
        Err(err) => IR::Err(err),
    }
}

fn run_import<'a>(
    gst: GlobalSymbolTable<'a>,
    import: Import<'a>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    match import {
        Import::Total { module, rename } => {
            let (gst, key) = load_module(gst, &module)?;
            let alias = rename
                .map(|r| r.node)
                .unwrap_or_else(|| last_segment(module.node));
            Ok(gst.bind_alias(alias, key))
        }
        Import::Partial { module, items } => {
            let (gst, key) = load_module(gst, &module)?;
            apply_import_items(gst, &Spanned::new(module.span, key), items)
        }
        Import::Greedy { module } => {
            let (gst, key) = load_module(gst, &module)?;
            take_everything(gst, &Spanned::new(module.span, key))
        }
    }
}

fn take_everything<'a>(
    gst: GlobalSymbolTable<'a>,
    module: &Spanned<&'a str>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    gst.exports_of(module.node)
        .into_iter()
        .try_fold(gst, |gst, (kind, name)| {
            take_import_item(
                gst,
                module,
                kind,
                Spanned::new(module.span.clone(), name),
                None,
            )
        })
}

fn last_segment(path: &str) -> &str {
    path.rsplit(MODULE_PATH_KW).next().unwrap_or(path)
}

fn owner_dir(source: &dyn ModuleSource, dir: &FsPath, root: &FsPath) -> Option<PathBuf> {
    if dir == root {
        return None;
    }
    let parent = dir.parent()?;
    let name = dir.file_name()?.to_str()?;
    source
        .is_file(&parent.join(format!("{name}.b2")))
        .then(|| parent.to_path_buf())
}

fn locate_module<'a>(
    gst: &GlobalSymbolTable<'a>,
    module: &Spanned<&'a str>,
) -> Result<(String, PathBuf), IE<'a>> {
    let unreachable = || IE::ImportUnreachable {
        module: module.clone(),
    };
    let home = gst.home_dir();
    let root = gst.module_root();
    let segments: Vec<&str> = module.node.split(MODULE_PATH_KW).collect();
    let own = gst.current_module().map(last_segment);
    let dir = match segments.as_slice() {
        [head] if *head != IMPORT_PARENT_KW => home,
        [IMPORT_PARENT_KW, _] => {
            owner_dir(gst.module_source(), &home, root).ok_or_else(unreachable)?
        }
        [head, _] if *head != IMPORT_PARENT_KW && Some(*head) == own => home.join(head),
        _ => return Err(unreachable()),
    };
    let file = dir.join(format!("{}.b2", last_segment(module.node)));
    let key = file
        .strip_prefix(root)
        .unwrap_or(&file)
        .with_extension("")
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(MODULE_PATH_KW);
    Ok((key, file))
}

fn load_module<'a>(
    gst: GlobalSymbolTable<'a>,
    module: &Spanned<&'a str>,
) -> Result<(GlobalSymbolTable<'a>, &'a str), IE<'a>> {
    let (key, path) = locate_module(&gst, module)?;
    if let Some(loaded) = gst.loaded_key(&key) {
        return Ok((gst, loaded));
    }
    let name: &'a str = Box::leak(key.into_boxed_str());
    let dir = path.parent().map(FsPath::to_path_buf).unwrap_or_default();
    let contents: &'a str = match gst.module_source().read(&path) {
        Ok(contents) => Box::leak(contents.into_boxed_str()),
        Err(err) => {
            return Err(IE::IOError {
                path: path.display().to_string(),
                error: format!("{err:?}"),
            });
        }
    };
    let input = Input::new(contents);
    let statements = match PModule::parse_program(input) {
        Ok((rest, parsed)) if rest.trim().is_empty() => parsed.statements(),
        Ok((rest, _)) => {
            return Err(IE::ParseError {
                module: name.to_string(),
                error: format!("Failed to parse module: {rest}"),
            });
        }
        Err(err) => {
            return Err(IE::ParseError {
                module: name.to_string(),
                error: convert_error(input, err),
            });
        }
    };
    let saved = gst.frame();
    let scope = gst.current_scope();
    let mut gst = gst
        .mark_loaded(name)
        .with_module_dir(name, dir)
        .with_frame(Frame {
            module: Some(name),
            load_top: Some(scope),
            floor: scope + 1,
            reach: 0,
        });
    for statement in statements {
        gst = match interpret(gst, statement) {
            IR::Ok { gst, .. } => gst,
            IR::Err(error) => {
                return Err(IE::Import {
                    module: module.clone(),
                    error: Box::new(error),
                });
            }
        };
    }
    let gst = gst.commit_exports(name).map_err(|error| IE::Import {
        module: module.clone(),
        error: Box::new(error),
    })?;
    Ok((gst.with_frame(saved), name))
}

fn missing_import<'a>(
    module: &Spanned<&'a str>,
    kind: &ImportKind,
    name: &Spanned<&'a str>,
) -> IE<'a> {
    IE::ImportMissingItem {
        module: module.clone(),
        kind: format!("{kind:?}").to_uppercase(),
        name: name.clone(),
    }
}

fn apply_import_items<'a>(
    gst: GlobalSymbolTable<'a>,
    module: &Spanned<&'a str>,
    items: Vec<ImportItem<'a>>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    items.into_iter().try_fold(gst, |gst, item| match item {
        ImportItem::Item { kind, name, rename } => {
            take_import_item(gst, module, kind, name, rename)
        }
        ImportItem::Nested(Import::Total {
            module: inner,
            rename,
        }) => {
            let target = nested_module(&gst, module, &inner)?;
            let alias = rename.map(|r| r.node).unwrap_or(inner.node);
            Ok(gst.bind_alias(alias, target))
        }
        ImportItem::Nested(Import::Partial {
            module: inner,
            items,
        }) => {
            let target = nested_module(&gst, module, &inner)?;
            apply_import_items(gst, &Spanned::new(inner.span, target), items)
        }
        ImportItem::Nested(Import::Greedy { module: inner }) => {
            let target = nested_module(&gst, module, &inner)?;
            take_everything(gst, &Spanned::new(inner.span, target))
        }
    })
}

fn nested_module<'a>(
    gst: &GlobalSymbolTable<'a>,
    outer: &Spanned<&'a str>,
    inner: &Spanned<&'a str>,
) -> Result<&'a str, IE<'a>> {
    gst.module_alias(outer.node, inner.node)
        .ok_or_else(|| missing_import(outer, &ImportKind::Module, inner))
}

fn take_import_item<'a>(
    gst: GlobalSymbolTable<'a>,
    module: &Spanned<&'a str>,
    kind: ImportKind,
    name: Spanned<&'a str>,
    rename: Option<Spanned<&'a str>>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    let local = rename.as_ref().map(|r| r.node).unwrap_or(name.node);
    let from = module.node;
    let missing = || missing_import(module, &kind, &name);
    match kind {
        ImportKind::Variable => {
            let var = gst
                .export_var(from, name.node)
                .cloned()
                .ok_or_else(missing)?;
            Ok(gst.insert_var_ass(local, var))
        }
        ImportKind::Function => {
            let mut decl = gst
                .export_fn_decl(from, name.node)
                .cloned()
                .ok_or_else(missing)?;
            let imp = gst.export_fn_impl(from, name.node).cloned();
            let native = gst.export_native_fn(from, name.node);
            decl.identifier = Spanned::new(decl.identifier.span.clone(), local);
            let mut gst = gst.bind_fn_decl(local, decl);
            if let Some(mut imp) = imp {
                imp.identifier = Spanned::new(imp.identifier.span.clone(), local);
                gst = gst.bind_fn_impl(local, imp);
            }
            if let Some(native) = native {
                gst = gst.insert_native_fn(local, native);
            }
            Ok(gst)
        }
        ImportKind::Type => {
            let structure = gst.export_struct_decl(from, name.node).cloned();
            let enumeration = gst.export_enum_decl(from, name.node).cloned();
            let alias = gst.export_type_decl(from, name.node).cloned();
            if structure.is_none() && enumeration.is_none() && alias.is_none() {
                return Err(missing());
            }
            let mut gst = gst;
            if let Some(decl) = structure {
                gst = gst.bind_struct_decl(local, decl);
            }
            if let Some(decl) = enumeration {
                gst = gst.bind_enum_decl(local, decl);
            }
            if let Some(decl) = alias {
                gst = gst.bind_type_decl(local, decl);
            }
            Ok(gst)
        }
        ImportKind::Skill => {
            let decl = gst
                .export_skill(from, name.node)
                .cloned()
                .ok_or_else(missing)?;
            Ok(gst.bind_skill(local, decl))
        }
        ImportKind::Module => {
            let target = gst.module_alias(from, name.node).ok_or_else(missing)?;
            Ok(gst.bind_alias(local, target))
        }
    }
}

pub fn unpack_expr<'a>(
    gst: &GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
) -> Result<Vec<Spanned<PExpr<'a>>>, IE<'a>> {
    let span = expr.span;
    match expr.node {
        PExpr::Nil => Err(IE::UnpackingNonUnpackableType(Type::nil())),
        PExpr::Literal(p) => match p {
            Primitive::Int(_) => Err(IE::UnpackingNonUnpackableType(Type::int())),
            Primitive::Float(_) => Err(IE::UnpackingNonUnpackableType(Type::float())),
            Primitive::Str(_) => Err(IE::UnpackingNonUnpackableType(Type::str())),
            Primitive::Bool(_) => Err(IE::UnpackingNonUnpackableType(Type::bool())),
        },
        PExpr::Tuple(fst, snd) => {
            let mut fst_lst = unpack_expr(gst, *fst.clone()).unwrap_or_else(|_| vec![*fst.clone()]);
            let mut snd_lst = unpack_expr(gst, *snd.clone()).unwrap_or(vec![*snd.clone()]);
            fst_lst.append(&mut snd_lst);
            Ok(fst_lst)
        }
        PExpr::List(lst) => Ok(lst),
        PExpr::Variable(var) => match gst.lookup_var(var) {
            Some(val) => unpack_expr(gst, val.value.clone()),
            None => Err(IE::UndefinedVariable(Spanned { span, node: var })),
        },
        PExpr::Group(inner) => unpack_expr(gst, *inner),
        PExpr::FunctionCall {
            ident: identifier,
            arguments,
        } => unpack_expr(gst, call_function(&gst, identifier, arguments)?),
        PExpr::MethodCall {
            ident,
            arguments,
            receiver,
            skill,
        } => unpack_expr(
            gst,
            call_method_on(gst, ident, arguments, *receiver, skill)?,
        ),
        PExpr::Op(b2_op) => Ok(vec![eval_operation(&gst, Spanned::new(span, *b2_op))?]),
        PExpr::Struct {
            field_implementations: _xs,
            ..
        } => todo!("Cant unpack struct"), //Ok(_xs.into_iter().map(|(_, x)| x).collect()),
        PExpr::StructFieldAccessing {
            ident: identifier,
            field,
        } => match gst.lookup_var(identifier.node) {
            Some(var) => {
                let b2_type = var
                    .variable_type
                    .as_ref()
                    .map(|t| t.node.clone())
                    .unwrap_or_else(|| infer_type(gst, &var.value));
                match &b2_type {
                    Type::Mono(MonoType::StructType(ident)) => {
                        match gst.lookup_struct_decl(ident.node) {
                            Some(struct_decl) => match struct_decl.fields.contains_key(&field) {
                                true => match &var.value.node {
                                    PExpr::Struct {
                                        field_implementations,
                                        ..
                                    } => match field_implementations.get(&field) {
                                        Some(expr) => unpack_expr(gst, expr.clone()),
                                        None => unreachable!(
                                            "Struct was checked for the field: {field}'s existance in an earlier branch, but did not exist: {var:?}"
                                        ),
                                    },
                                    v => unreachable!(
                                        "Struct was either typed or inferred as a struct, it was: {v:?}"
                                    ),
                                },
                                false => Err(IE::StructAccessingOnNonExistingField {
                                    ident: identifier,
                                    field,
                                }),
                            },
                            None => Err(IE::StructAccessingOnNonStruct(
                                identifier,
                                field,
                                b2_type.clone(),
                            )),
                        }
                    }
                    _ => Err(IE::StructAccessingOnNonStruct(
                        identifier,
                        field,
                        b2_type.clone(),
                    )),
                }
            }
            None => Err(IE::UndefinedVariable(identifier)),
        },
        PExpr::Enum { values, .. } => Ok(values),
    }
}

pub fn call_function<'a>(
    gst: &GlobalSymbolTable<'a>,
    ident: Spanned<&'a str>,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    if let Some(native) = gst.lookup_native_fn(ident.node) {
        let arguments = arguments
            .into_iter()
            .map(|arg| eval_expr(gst, arg))
            .collect::<Result<Vec<_>, _>>()?;
        return native(gst, arguments);
    }
    if let Some(fun) = gst.lookup_fn_impl(ident.node) {
        return invoke_function(gst, fun, arguments);
    }
    if gst.lookup_var(ident.node).is_some() {
        let target = eval_expr(
            gst,
            Spanned::new(ident.span.clone(), PExpr::Variable(ident.node)),
        )?;
        if let PExpr::Variable(name) = target.node {
            return call_function(gst, Spanned::new(ident.span, name), arguments);
        }
    }
    match gst.lookup_skill_of_method(ident.node) {
        Some(skill) => call_skill_method(gst, skill, ident, arguments),
        None => Err(IE::FnErrMissingImplementation(ident)),
    }
}

fn is_function<'a>(gst: &GlobalSymbolTable<'a>, ident: &'a str) -> bool {
    gst.lookup_native_fn(ident).is_some()
        || gst.lookup_fn_impl(ident).is_some()
        || gst.lookup_fn_decl(ident).is_some()
}

fn function_type<'a>(decl: &FunctionDeclaration<'a>) -> Type<'a> {
    let ret = decl.return_type.clone().unwrap_or_default();
    decl.parameters
        .iter()
        .rev()
        .fold(ret, |out, par| Spanned::empty(Type::fun(par.clone(), out)))
        .node
}

pub fn call_method_on<'a>(
    gst: &GlobalSymbolTable<'a>,
    ident: Spanned<&'a str>,
    arguments: Vec<Spanned<PExpr<'a>>>,
    receiver: Spanned<PExpr<'a>>,
    skill: Option<Spanned<&'a str>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let arguments = std::iter::once(receiver).chain(arguments).collect();
    match skill {
        Some(skill) => {
            let Some(decl) = gst.lookup_trait_decl(skill.node) else {
                return Err(IE::TraitErrUnknownSkill(skill));
            };
            call_skill_method(gst, decl.canonical(), ident, arguments)
        }
        None => call_function(gst, ident, arguments),
    }
}

pub fn call_method<'a>(
    gst: &GlobalSymbolTable<'a>,
    skill: Identifier<'a>,
    method: &'a str,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let Some(first) = arguments.first() else {
        return Err(IE::FnErrArgumentParity {
            expected: 1,
            got: 0,
        });
    };
    let r#type = dispatch_type(gst, &first.node);
    let applied = infer_applied_type(gst, &first.node);
    match gst.lookup_method_impl((skill, method, r#type.clone())) {
        Some(_) if !impl_bounds_hold(gst, skill, &applied) => Err(IE::TraitErrMissingDeclaration {
            r#type: Spanned::new(first.span.clone(), applied),
            skill: Spanned::empty(skill.ident),
        }),
        Some(MethodImpl::Source(fun)) => invoke_function(gst, fun, arguments),
        Some(MethodImpl::Native(fun)) => fun(gst, arguments),
        None => Err(IE::TraitErrMissingDeclaration {
            r#type: Spanned::new(first.span.clone(), r#type),
            skill: Spanned::empty(skill.ident),
        }),
    }
}

fn call_skill_method<'a>(
    gst: &GlobalSymbolTable<'a>,
    skill: Identifier<'a>,
    method: Spanned<&'a str>,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let arguments = arguments
        .into_iter()
        .map(|arg| eval_expr(gst, arg))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(first) = arguments.first() else {
        return Err(IE::FnErrArgumentParity {
            expected: 1,
            got: 0,
        });
    };
    let r#type = dispatch_type(gst, &first.node);
    let applied = infer_applied_type(gst, &first.node);
    match gst.lookup_method_impl((skill, method.node, r#type.clone())) {
        Some(_) if !impl_bounds_hold(gst, skill, &applied) => Err(IE::TraitErrMissingDeclaration {
            r#type: Spanned::new(first.span.clone(), applied),
            skill: Spanned::new(method.span, skill.ident),
        }),
        Some(MethodImpl::Source(fun)) => invoke_function(gst, fun, arguments),
        Some(MethodImpl::Native(fun)) => fun(gst, arguments),
        None => Err(IE::TraitErrMissingDeclaration {
            r#type: Spanned::new(first.span.clone(), r#type),
            skill: Spanned::new(method.span, skill.ident),
        }),
    }
}

// Moved out of `invoke_function` to reduce stack frame size. The locals here are
// freed on return, before `run_block` recurses, instead of staying in the frame
// for every recursion level, which allows for more recursions.
#[inline(never)]
fn bind_arguments<'a>(
    gst: &GlobalSymbolTable<'a>,
    fun: &FunctionImplementation<'a>,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    let parameters = &fun.parameters;
    let identifier = fun.identifier.clone();

    if arguments.len() > parameters.len() {
        return Err(IE::MoreArgumentsSuppliedToFunctionThanExpected(
            identifier,
            arguments,
            parameters.clone(),
        ));
    }
    let mut function_gst = gst.clone().scope().enter_call();
    let callee_scope = function_gst.current_scope();
    function_gst = function_gst.with_frame(Frame {
        module: fun.module,
        load_top: None,
        floor: callee_scope,
        reach: fun.scope,
    });
    let declared = function_gst
        .lookup_fn_decl(identifier.node)
        .or_else(|| gst.lookup_fn_decl(identifier.node))
        .cloned();
    let mut bindings = unify::Bindings::new();

    for (i, (arg, (par_id, opt_par))) in arguments
        .into_iter()
        .map(|x| Some(x))
        .chain((0..(parameters.len())).map(|_| None))
        .zip(parameters)
        .enumerate()
    {
        match (arg, opt_par.clone()) {
            (None, None) => {
                return Err(IE::FnErrMissingArgument(identifier, i, par_id.clone()));
            }
            (Some(arg), _) | (_, Some(arg)) => {
                let value = eval_expr(gst, arg)?;
                if let Some(decl) = &declared {
                    check_argument(gst, &identifier, decl, i, &value, &mut bindings)?;
                }
                function_gst = function_gst.insert_var_ass(
                    par_id.node,
                    VariableDeclarationAssignment {
                        identifier: par_id.clone(),
                        variable_type: None,
                        value,
                    },
                );
            }
        }
    }

    Ok(function_gst)
}

pub fn invoke_function<'a>(
    gst: &GlobalSymbolTable<'a>,
    fun: &FunctionImplementation<'a>,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    if gst.call_depth() >= max_call_depth() {
        return Err(IE::StackOverflow {
            function: fun.identifier.clone(),
            call_depth: gst.call_depth(),
        });
    }

    let function_gst = bind_arguments(gst, fun, arguments)?;

    match run_block(function_gst, fun.body.clone()) {
        IR::Ok {
            val: Completion::Return(v),
            ..
        } => Ok(v),
        IR::Ok {
            val: Completion::Normal(_),
            ..
        } => Ok(Spanned::empty(PExpr::Nil)),
        IR::Ok {
            val: Completion::Break,
            ..
        } => Err(IE::BreakOutsideLoop),
        IR::Ok {
            val: Completion::Continue,
            ..
        } => Err(IE::ContinueOutsideLoop),
        IR::Err(e) => Err(e),
    }
}

fn write_list_element<'a>(
    gst: &GlobalSymbolTable<'a>,
    ident: &Spanned<&'a str>,
    indices: Vec<Spanned<PExpr<'a>>>,
    reassignment: Option<Spanned<BinOp>>,
    new_value: Spanned<PExpr<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let current = gst
        .lookup_var(ident.node)
        .map(|var| var.value.clone())
        .ok_or_else(|| IE::UndefinedVariable(ident.clone()))?;
    let current = eval_expr(gst, current)?;
    let indices = indices
        .into_iter()
        .map(|index| eval_expr(gst, index))
        .collect::<Result<Vec<_>, _>>()?;
    let new_value = eval_expr(gst, new_value)?;
    update_at(&current, &indices, &|old| match &reassignment {
        None => Ok(new_value.clone()),
        Some(op) => eval_operation(
            gst,
            Spanned::new(
                op.span.clone(),
                B2Op::binary(old.node.clone(), op.node.clone(), new_value.node.clone()),
            ),
        ),
    })
}

fn update_at<'a>(
    list: &Spanned<PExpr<'a>>,
    path: &[Spanned<PExpr<'a>>],
    update: &dyn Fn(&Spanned<PExpr<'a>>) -> Result<Spanned<PExpr<'a>>, IE<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let Some((index, rest)) = path.split_first() else {
        return update(list);
    };
    let PExpr::List(items) = &list.node else {
        return Err(IE::IndexingErrorInvalidIndexee {
            indexee: list.clone(),
        });
    };
    let PExpr::Literal(Primitive::Int(n)) = &index.node else {
        return Err(IE::IndexingErrorInvalidType {
            index: index.clone(),
            indexee: list.clone(),
        });
    };
    let n = *n;
    if n < 0 || (n as usize) >= items.len() {
        return Err(IE::IndexingErrorOutOfBounds {
            index: n as isize,
            bounds: items.len(),
        });
    }
    let mut items = items.clone();
    items[n as usize] = update_at(&items[n as usize], rest, update)?;
    Ok(Spanned::new(list.span.clone(), PExpr::List(items)))
}

pub fn eval_operation<'a>(
    gst: &GlobalSymbolTable<'a>,
    op: Spanned<B2Op<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let span = op.span.clone();
    let (skill, method) = op.skill();
    let eval = |expr: &PExpr<'a>| eval_expr(gst, Spanned::new(span.clone(), expr.clone()));
    let arguments = match op.inner() {
        B2OpInner::Postfix(expr, Postfix::Index(idx)) => vec![eval(expr)?, eval(idx)?],
        B2OpInner::Postfix(expr, _) | B2OpInner::Prefix(UniOp::Neg, expr) => vec![eval(expr)?],
        B2OpInner::Binary(l, _, r) => vec![eval(l)?, eval(r)?],
    };
    call_method(gst, gst.skill_named(skill), method, arguments)
}

fn validate_enum_construction<'a>(
    gst: &GlobalSymbolTable<'a>,
    ident: &Spanned<Reference<'a>>,
    instance: &Spanned<&'a str>,
    values: Vec<Spanned<PExpr<'a>>>,
) -> Result<Vec<Spanned<PExpr<'a>>>, IE<'a>> {
    let decl = gst
        .lookup_enum_decl(ident.node)
        .ok_or_else(|| IE::UnknownEnum(ident.bare()))?;
    let (_, payloads) = decl
        .enumerations
        .iter()
        .find(|(name, _)| name.node == instance.node)
        .ok_or_else(|| IE::UnknownEnumVariant {
            r#enum: ident.bare(),
            variant: instance.clone(),
        })?;
    if payloads.len() != values.len() {
        return Err(IE::EnumVariantArity {
            r#enum: ident.bare(),
            variant: instance.clone(),
            expected: payloads.len(),
            got: values.len(),
        });
    }
    let own_type = match decl.generics.is_empty() {
        true => Type::enum_type(Spanned::new(ident.span.clone(), decl.canonical())),
        false => Type::Mono(MonoType::TypeVarGen {
            ident: Spanned::new(ident.span.clone(), Reference::Resolved(decl.canonical())),
            generics: decl
                .generics
                .iter()
                .map(|(name, _)| {
                    GenericArg::new(
                        Spanned::new(name.span.clone(), Type::generic(name.clone())),
                        None,
                    )
                })
                .collect(),
        }),
    };
    let mut bindings = unify::Bindings::new();
    for (value, payload) in values.iter().zip(payloads.iter()) {
        let expected_type =
            &Spanned::new(payload.span.clone(), subst_self(&payload.node, &own_type));
        let inferred_type = infer_applied_type(gst, &value.node);
        if let Err(mismatch) = unify::unify(
            gst,
            &decl.generics,
            expected_type,
            &inferred_type,
            &mut bindings,
        ) {
            return Err(mismatch_error(
                &ident.bare(),
                value.span.clone(),
                mismatch,
                || IE::EnumTypeMissmatch {
                    r#enum: ident.bare(),
                    inferred_type: Spanned::new(value.span.clone(), inferred_type),
                    expected_type: expected_type.clone(),
                },
            ));
        }
    }
    Ok(values)
}

fn mismatch_error<'a>(
    owner: &Spanned<&'a str>,
    span: common::spanned::Span,
    mismatch: unify::Mismatch<'a>,
    on_types: impl FnOnce() -> IE<'a>,
) -> IE<'a> {
    match mismatch {
        unify::Mismatch::Types => on_types(),
        unify::Mismatch::BoundNotMet {
            generic,
            skill,
            actual,
        } => IE::GenericBoundNotMet {
            owner: owner.clone(),
            generic,
            skill,
            actual: Spanned::new(span, actual),
        },
        unify::Mismatch::Conflict {
            generic,
            bound_to,
            actual,
        } => IE::GenericConflict {
            owner: owner.clone(),
            generic,
            bound_to,
            actual: Spanned::new(span, actual),
        },
    }
}

fn check_argument<'a>(
    gst: &GlobalSymbolTable<'a>,
    function: &Spanned<&'a str>,
    decl: &FunctionDeclaration<'a>,
    index: usize,
    value: &Spanned<PExpr<'a>>,
    bindings: &mut unify::Bindings<'a>,
) -> Result<(), IE<'a>> {
    let Some(expected) = decl.parameters.get(index) else {
        return Ok(());
    };
    let actual = infer_applied_type(gst, &value.node);
    unify::unify(gst, &decl.generics, &expected.node, &actual, bindings).map_err(|mismatch| {
        mismatch_error(function, value.span.clone(), mismatch, || {
            IE::ArgumentTypeMismatch {
                function: function.clone(),
                expected_type: expected.node.clone(),
                actual: Spanned::new(value.span.clone(), actual.clone()),
            }
        })
    })
}

pub fn compare_type<'a>(
    gst: &GlobalSymbolTable<'a>,
    expected: &Type<'a>,
    actual: &Type<'a>,
) -> bool {
    unify::unify(gst, &[], expected, actual, &mut unify::Bindings::new()).is_ok()
}

fn eval_all<'a>(
    gst: &GlobalSymbolTable<'a>,
    exprs: Vec<Spanned<PExpr<'a>>>,
) -> Result<Vec<Spanned<PExpr<'a>>>, IE<'a>> {
    exprs.into_iter().map(|e| eval_expr(gst, e)).collect()
}

pub fn eval_expr<'a>(
    gst: &GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let span = expr.clone().span;
    match expr.node {
        PExpr::Variable(ident) => match gst.lookup_var(ident) {
            Some(dcl) => eval_expr(gst, dcl.value.clone()),
            None if is_function(gst, ident) => Ok(expr),
            None => Err(IE::UndefinedVariable(Spanned { span, node: ident })),
        },
        PExpr::Group(inner) => eval_expr(gst, *inner),
        PExpr::FunctionCall {
            ident: identifier,
            arguments,
        } => call_function(gst, identifier, arguments),
        PExpr::MethodCall {
            ident,
            arguments,
            receiver,
            skill,
        } => call_method_on(gst, ident, arguments, *receiver, skill),
        PExpr::Op(op) => eval_operation(gst, Spanned::new(span, *op)),
        PExpr::StructFieldAccessing {
            ident: identifier,
            field,
        } => match gst.lookup_var(identifier.node) {
            Some(dcl) => match &dcl.value.node {
                PExpr::Struct {
                    field_implementations,
                    ..
                } => field_implementations.get(&field).cloned().ok_or_else(|| {
                    IE::StructAccessingOnNonExistingField {
                        ident: identifier,
                        field,
                    }
                }),
                other => Err(IE::StructAccessingOnNonStruct(
                    identifier,
                    field,
                    infer_type(gst, other),
                )),
            },
            None => Err(IE::StructAccessingOnNonExistingStruct {
                ident: identifier,
                field,
            }),
        },
        PExpr::Tuple(fst, snd) => Ok(Spanned::new(
            span,
            PExpr::Tuple(
                Box::new(eval_expr(gst, *fst)?),
                Box::new(eval_expr(gst, *snd)?),
            ),
        )),
        PExpr::List(elements) => Ok(Spanned::new(span, PExpr::List(eval_all(gst, elements)?))),
        PExpr::Enum {
            ident,
            instance,
            values,
        } => {
            let ident = match gst.lookup_enum_decl(ident.node) {
                Some(decl) => Spanned::new(ident.span, Reference::Resolved(decl.canonical())),
                None => ident,
            };
            Ok(Spanned::new(
                span,
                PExpr::Enum {
                    values: validate_enum_construction(
                        gst,
                        &ident,
                        &instance,
                        eval_all(gst, values)?,
                    )?,
                    ident,
                    instance,
                },
            ))
        }
        PExpr::Struct {
            ident,
            field_implementations,
        } => Ok(Spanned::new(
            span,
            PExpr::Struct {
                ident: match gst.lookup_struct_decl(ident.node) {
                    Some(decl) => Spanned::new(ident.span, Reference::Resolved(decl.canonical())),
                    None => return Err(IE::UnknownStruct(ident.bare())),
                },
                field_implementations: field_implementations
                    .into_iter()
                    .map(|(field, value)| Ok((field, eval_expr(gst, value)?)))
                    .collect::<Result<_, IE<'a>>>()?,
            },
        )),
        PExpr::Nil | PExpr::Literal(_) => Ok(expr),
    }
}

pub fn assign<'a>(
    gst: GlobalSymbolTable<'a>,
    ident: &'a str,
    mut dcl: VariableDeclarationAssignment<'a>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    dcl.value = eval_expr(&gst, dcl.value)?;
    if let Some(expected) = &dcl.variable_type {
        let fn_ref = match &dcl.value.node {
            PExpr::Variable(name) if gst.lookup_var(*name).is_none() => gst.lookup_fn_decl(*name),
            _ => None,
        };
        let fits = match fn_ref {
            Some(decl) => unify::unify(
                &gst,
                &decl.generics,
                &function_type(decl),
                &expected.node,
                &mut unify::Bindings::new(),
            )
            .is_ok(),
            None => unify::unify(
                &gst,
                &[],
                &expected.node,
                &infer_applied_type(&gst, &dcl.value.node),
                &mut unify::Bindings::new(),
            )
            .is_ok(),
        };
        let actual = infer_applied_type(&gst, &dcl.value.node);
        if !fits {
            return Err(IE::VariableTypeMismatch {
                variable: dcl.identifier.clone(),
                expected_type: expected.node.clone(),
                actual: Spanned::new(dcl.value.span.clone(), actual),
            });
        }
    }
    Ok(gst.insert_var_ass(ident, dcl))
}

pub fn reassign<'a>(
    gst: GlobalSymbolTable<'a>,
    ident: &'a str,
    mut dcl: VariableDeclarationAssignment<'a>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    dcl.value = eval_expr(&gst, dcl.value)?;
    if let Some(existing) = gst.lookup_var(ident).cloned() {
        let expected = match (&existing.variable_type, &existing.value.node) {
            (Some(annotated), _) => Some(annotated.node.clone()),
            (None, PExpr::Nil) => None,
            (None, current) => Some(infer_applied_type(&gst, current)),
        };
        if let Some(expected) = expected {
            let actual = infer_applied_type(&gst, &dcl.value.node);
            let fits =
                unify::unify(&gst, &[], &expected, &actual, &mut unify::Bindings::new()).is_ok();
            if !fits {
                return Err(IE::VariableTypeMismatch {
                    variable: dcl.identifier.clone(),
                    expected_type: expected,
                    actual: Spanned::new(dcl.value.span.clone(), actual),
                });
            }
        }
        dcl.variable_type = existing.variable_type;
    }
    Ok(gst.reassign_var(ident, dcl))
}

#[derive(Debug)]
pub struct EvalError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(src.len());
    let before = &src[..offset];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, col)
}

pub fn eval_line<'a>(
    gst: GlobalSymbolTable<'a>,
    line: &'a str,
) -> Result<(GlobalSymbolTable<'a>, PExpr<'a>), EvalError> {
    let input = Input::new(line);
    let (expr, stmt): (Option<PExpr>, Option<PStmt>) = match PStmt::parse_statement(input.clone()) {
        Ok(stmt) => (None, Some(stmt.1)),
        Err(_) => match PExpr::parse_expr(input) {
            Ok((r, val)) if r.trim().is_empty() => (Some(val), None),
            Ok((r, val)) => {
                let rest = r.fragment().trim_start();
                let offset = line.len() - rest.len();
                let (l, c) = line_col(line, offset);
                let message = match rest.chars().next() {
                    Some(ch) => format!("unexpected '{}' after '{}'", ch, val.to_b2()),
                    None => format!("unexpected end of input after '{}'", val.to_b2()),
                };
                return Err(EvalError {
                    line: l,
                    col: c,
                    message,
                });
            }
            Err(ie) => {
                let offset = error_offset(&input, &ie);
                let (l, c) = line_col(line, offset);
                let message = convert_error(input, ie)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                return Err(EvalError {
                    line: l,
                    col: c,
                    message,
                });
            }
        },
    };
    if let Some(stmt) = stmt {
        match interpret(gst, stmt) {
            IR::Ok {
                gst,
                val: Completion::Normal(val),
            }
            | IR::Ok {
                gst,
                val: Completion::Return(val),
            } => {
                return Ok((gst, val.node));
            }
            IR::Ok { gst, .. } => {
                return Ok((gst, PExpr::Nil));
            }
            IR::Err(ie) => {
                let message = ie.convert_error();
                let (line, col) = ie.location();
                return Err(EvalError { line, col, message });
            }
        }
    }

    if let Some(expr) = expr {
        match eval_expr(&gst, Spanned::empty(expr)) {
            Ok(val) => {
                return Ok((gst, val.node));
            }
            Err(ie) => {
                let message = ie.convert_error();
                let (line, col) = ie.location();
                return Err(EvalError { line, col, message });
            }
        }
    }

    Err(EvalError {
        line: 1,
        col: 1,
        message: format!(
            "could not parse '{}' as a statement or expression",
            line.trim()
        ),
    })
}

pub fn with_prelude<'a>(gst: GlobalSymbolTable<'a>) -> Result<GlobalSymbolTable<'a>, String> {
    let dir = std::env::var_os("B2_PRELUDE").ok_or_else(|| "B2_PRELUDE is not set".to_string())?;
    let user_root = gst.module_root().to_path_buf();
    let stmt = match PStmt::parse_statement(Input::new("IMPORT MODULE PRELUDE GREEDILY;")) {
        Ok((_, stmt)) => stmt,
        Err(e) => return Err(format!("the prelude import does not parse: {e:?}")),
    };
    let gst = match interpret(gst.with_module_root(dir), stmt) {
        IR::Ok { gst, .. } => gst,
        IR::Err(ie) => {
            return Err(format!(
                "could not load the prelude: {}",
                ie.convert_error()
            ));
        }
    };
    Ok(gst.with_module_root(user_root))
}

pub fn interpret_file() {
    with_big_stack(|| {
        let Some(arg) = std::env::args().nth(1) else {
            eprintln!("usage: interpreter <file>");
            std::process::exit(2);
        };
        let path = PathBuf::from(arg);
        let contents = match std::fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(err) => {
                eprintln!("[Error]: could not read {}: {err}", path.display());
                std::process::exit(1);
            }
        };
        let contents: &'static str = Box::leak(contents.into_boxed_str());
        let input = Input::new(contents);
        let module = match PModule::parse_program(input) {
            Ok((_, module)) => module,
            Err(err) => {
                eprintln!("[Error]: {}", convert_error(input, err));
                std::process::exit(1);
            }
        };
        let root = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let root = root.canonicalize().unwrap_or(root);
        let name: &'static str = Box::leak(module.idents().0.to_string().into_boxed_str());
        let gst = match with_prelude(GlobalSymbolTable::new().with_module_root(root.clone())) {
            Ok(gst) => gst,
            Err(err) => {
                eprintln!("[Error]: {err}");
                std::process::exit(1);
            }
        };
        let scope = gst.current_scope();
        let gst = gst
            .mark_loaded(name)
            .with_module_dir(name, root)
            .with_frame(Frame {
                module: Some(name),
                load_top: Some(scope),
                floor: scope + 1,
                reach: 0,
            });
        let result = match run_block(gst, module.statements()) {
            IR::Ok { gst, val } => match gst.commit_exports(name) {
                Ok(gst) => IR::Ok { gst, val },
                Err(error) => IR::Err(error),
            },
            other => other,
        };
        if let IR::Err(ie) = result {
            let (line, col) = ie.location();
            eprintln!("[Error] {line}:{col}: {}", ie.convert_error());
            std::process::exit(1);
        }
    })
}

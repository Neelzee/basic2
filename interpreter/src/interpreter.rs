use crate::{
    common::utils::{infer_type, nil},
    interpreter::{
        gst::{GlobalSymbolTable, MethodImpl, lookup_native_method},
        gstate::{Completion, IE, IR},
    },
};
use common::{
    ToB2,
    consts::skills::{INDEX_METHOD_SKILL_KW, INDEX_SKILL_KW},
    spanned::Spanned,
    types::{MonoType, Type},
};
use parser::{
    common::{B2Op, B2OpInner, binop::BinOp, postfix::Postfix, primitive::Primitive, uniop::UniOp},
    pexpr::PExpr,
    pstmt::{
        Import, PStmt,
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
use std::collections::HashMap;

pub enum InterpreterError<'a> {
    Foo(&'a str),
}

pub mod gst;
pub mod gstate;
pub mod native;
pub mod skills;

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
        PStmt::Import(import) => import_module(gst, import).map(|_| nil()),
        PStmt::VariableReassignment {
            ident: identifier,
            reassignment: None,
            new_value,
        } => match assign(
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
                Ok(new_value) => match assign(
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
            indexee,
            index,
            reassignment,
            new_value,
        } => {
            let indexee_type = infer_type(&gst, &indexee);
            let index_type = infer_type(&gst, &index);
            let r#type = Type::tuple(Spanned::empty(indexee_type), Spanned::empty(index_type));
            match gst.lookup_method_impl((INDEX_SKILL_KW, INDEX_METHOD_SKILL_KW, r#type.clone())) {
                Some(MethodImpl::Source(fun)) => {
                    match invoke_function(&gst, fun, vec![indexee, index]) {
                        Ok(new_value) => todo!(),
                        Err(err) => IR::Err(err),
                    }
                }
                Some(MethodImpl::Native(fun)) => match fun(vec![indexee, index]) {
                    Ok(new_value) => todo!(),
                    Err(err) => IR::Err(err),
                },
                None => IR::Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(INDEX_SKILL_KW),
                }),
            }
        }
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
                    if decl.fields.contains_key(&field) {
                        let mut field_implementations = field_implementations.clone();
                        field_implementations.insert(field, new_value);
                        IR::Ok {
                            gst: gst.clone().insert_var_ass(
                                ident.node,
                                VariableDeclarationAssignment {
                                    identifier: ident,
                                    variable_type: Some(Spanned::empty(Type::r#struct(
                                        struct_ident.clone(),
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
        PStmt::WhenStatement { expr, branches } => match expr.node {
            PExpr::Nil => todo!(),
            PExpr::Literal(primitive) => todo!(),
            PExpr::Tuple(spanned, spanned1) => todo!(),
            PExpr::List(spanneds) => todo!(),
            PExpr::Variable(ident) => match gst.lookup_var(ident) {
                Some(VariableDeclarationAssignment {
                    value:
                        Spanned {
                            span: list_span,
                            node: PExpr::List(xs),
                        },
                    ..
                }) => {
                    for (mtch, body) in branches {
                        match (mtch, xs.as_slice()) {
                            (WhenMatch::EmptyList { condition }, []) => {
                                match condition.map(|expr| eval_expr(&gst, expr)) {
                                    Some(Err(err)) => {
                                        return IR::Err(err);
                                    }
                                    Some(Ok(Spanned {
                                        node: PExpr::Literal(Primitive::Bool(b)),
                                        ..
                                    })) if b => {
                                        return IR::Ok { gst, val: nil() }.scope(|(gst, _)| {
                                            body.into_iter().fold(
                                                IR::Ok { gst, val: nil() },
                                                move |acc, stmt| {
                                                    acc.and_then(|(gst, _)| interpret(gst, stmt))
                                                },
                                            )
                                        });
                                    }
                                    None => {
                                        return IR::Ok { gst, val: nil() }.scope(|(gst, _)| {
                                            body.into_iter().fold(
                                                IR::Ok { gst, val: nil() },
                                                move |acc, stmt| {
                                                    acc.and_then(|(gst, _)| interpret(gst, stmt))
                                                },
                                            )
                                        });
                                    }
                                    Some(Ok(Spanned {
                                        node: PExpr::Literal(Primitive::Bool(_)),
                                        ..
                                    })) => continue,
                                    Some(_) => todo!("Invalid type"),
                                }
                            }
                            (WhenMatch::Singleton { ident, condition }, [x]) => {
                                let gst = gst.clone().scope().insert_var_ass(
                                    ident,
                                    VariableDeclarationAssignment {
                                        identifier: ident.into(),
                                        variable_type: None,
                                        value: x.clone(),
                                    },
                                );
                                match condition.map(|expr| eval_expr(&gst, expr)) {
                                    Some(Err(err)) => {
                                        return IR::Err(err);
                                    }
                                    Some(Ok(Spanned {
                                        node: PExpr::Literal(Primitive::Bool(b)),
                                        ..
                                    })) if b => {
                                        return IR::Ok { gst, val: nil() }
                                            .scope(|(gst, _)| {
                                                body.into_iter().fold(
                                                    IR::Ok { gst, val: nil() },
                                                    move |acc, stmt| {
                                                        acc.and_then(|(gst, _)| {
                                                            interpret(gst, stmt)
                                                        })
                                                    },
                                                )
                                            })
                                            .and_then(|(gst, val)| IR::Ok {
                                                gst: gst.drop_scope(),
                                                val,
                                            });
                                    }
                                    None => {
                                        return IR::Ok { gst, val: nil() }
                                            .scope(|(gst, _)| {
                                                body.into_iter().fold(
                                                    IR::Ok { gst, val: nil() },
                                                    move |acc, stmt| {
                                                        acc.and_then(|(gst, _)| {
                                                            interpret(gst, stmt)
                                                        })
                                                    },
                                                )
                                            })
                                            .and_then(|(gst, val)| IR::Ok {
                                                gst: gst.drop_scope(),
                                                val,
                                            });
                                    }
                                    Some(Ok(Spanned {
                                        node: PExpr::Literal(Primitive::Bool(_)),
                                        ..
                                    })) => continue,
                                    Some(_) => todo!("Invalid type"),
                                }
                            }
                            (
                                WhenMatch::VariadicList {
                                    idents,
                                    remainder,
                                    condition,
                                },
                                _,
                            ) => {
                                let ident_count = idents.len();
                                let expr_count = xs.len();

                                if ident_count > expr_count {
                                    return IR::Err(IE::UnpackingCountMissmatch {
                                        ident_count,
                                        expr_count,
                                    });
                                }

                                let mut ys = xs.clone();
                                ys.reverse();
                                let mut gst = gst.clone().scope();

                                for ident in idents {
                                    gst = gst.insert_var_ass(
                                        ident,
                                        VariableDeclarationAssignment {
                                            identifier: ident.into(),
                                            variable_type: None,
                                            value: ys.pop().unwrap().clone(),
                                        },
                                    );
                                }

                                if let Some(ident) = remainder {
                                    ys.reverse();
                                    gst = gst.insert_var_ass(
                                        ident.node,
                                        VariableDeclarationAssignment {
                                            identifier: ident,
                                            variable_type: None,
                                            value: Spanned {
                                                span: list_span.clone(),
                                                node: PExpr::List(ys),
                                            },
                                        },
                                    );
                                }

                                match condition
                                    .map(|expr| eval_expr(&gst, expr))
                                    .unwrap_or_else(|| Ok(Spanned::empty(PExpr::bool(true))))
                                {
                                    Ok(Spanned {
                                        node: PExpr::Literal(Primitive::Bool(b)),
                                        ..
                                    }) => {
                                        if b {
                                            return body
                                                .into_iter()
                                                .fold(
                                                    IR::Ok { gst, val: nil() },
                                                    move |acc, stmt| {
                                                        acc.and_then(|(gst, _)| {
                                                            interpret(gst, stmt)
                                                        })
                                                    },
                                                )
                                                .and_then(|(gst, val)| IR::Ok {
                                                    gst: gst.drop_scope(),
                                                    val,
                                                });
                                        } else {
                                            continue;
                                        }
                                    }
                                    Ok(_) => todo!(),
                                    Err(err) => {
                                        return IR::Err(err);
                                    }
                                }
                            }
                            (WhenMatch::CatchAll { ident, condition }, _) => {
                                let gst = gst.clone().scope().insert_var_ass(
                                    ident,
                                    VariableDeclarationAssignment {
                                        identifier: ident.into(),
                                        variable_type: None,
                                        value: Spanned {
                                            span: list_span.clone(),
                                            node: PExpr::List(xs.clone()),
                                        },
                                    },
                                );
                                match condition
                                    .map(|expr| eval_expr(&gst, expr))
                                    .unwrap_or_else(|| Ok(Spanned::empty(PExpr::bool(true))))
                                {
                                    Ok(Spanned {
                                        node: PExpr::Literal(Primitive::Bool(b)),
                                        ..
                                    }) => {
                                        if b {
                                            return body
                                                .into_iter()
                                                .fold(
                                                    IR::Ok { gst, val: nil() },
                                                    move |acc, stmt| {
                                                        acc.and_then(|(gst, _)| {
                                                            interpret(gst, stmt)
                                                        })
                                                    },
                                                )
                                                .and_then(|(gst, val)| IR::Ok {
                                                    gst: gst.drop_scope(),
                                                    val,
                                                });
                                        } else {
                                            continue;
                                        }
                                    }
                                    Ok(_) => todo!(),
                                    Err(err) => {
                                        return IR::Err(err);
                                    }
                                }
                            }
                            _ => {
                                continue;
                            }
                        }
                    }

                    IR::Ok { gst, val: nil() }
                }
                Some(_) => todo!(),
                None => todo!(),
            },
            PExpr::Group(spanned) => todo!(),
            PExpr::FunctionCall { ident, arguments } => todo!(),
            PExpr::Op(b2_op) => todo!(),
            PExpr::Struct {
                ident,
                field_implementations,
            } => todo!(),
            PExpr::StructFieldAccessing { ident, field } => todo!(),
            PExpr::Enum {
                ident,
                instance,
                values,
            } => todo!(),
        },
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
            Ok((g, LoopStep::Next)) => match assign(g, ident, incrementer.clone()) {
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
        Decl::StrUnpk(StructUnpacking { identifiers, value }) => match value.node {
            PExpr::Struct {
                ident: identifier,
                field_implementations,
            } => {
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
                                ident: identifier,
                                field: field_key,
                            });
                        }
                    }
                }
                IR::Ok { gst, val: () }
            }
            _ => todo!("How to unpack this?"),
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
    match ipl {
        Impl::FnImpl(FunctionImplementation {
            identifier,
            parameters,
            body,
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
            let skill = til.skill_identifier.node;
            let ty = til.type_identifier.node.clone();
            let mut g = gst;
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
                    match lookup_native_method(key.clone()) {
                        Some(imp) => imp,
                        None => {
                            return IR::Err(IE::NoNativeImplementation {
                                r#type: til.type_identifier,
                                skill: til.skill_identifier,
                                method: f.identifier,
                            });
                        }
                    }
                } else {
                    MethodImpl::Source(f)
                };
                implemented.push(method);
                g = g.insert_method_impl(key, imp);
            }
            for d in &decl.decls {
                if !implemented.contains(&d.0.node) {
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

pub fn import_module<'a>(gst: GlobalSymbolTable<'a>, import: Import<'a>) -> IR<'a, ()> {
    todo!("Implement imports of modules in the interpreter")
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
            let mut fst_lst = unpack_expr(gst, *fst.clone()).unwrap_or(vec![]);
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
                    Type::Mono(MonoType::TypeVar(ident)) => {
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
                                    ident: ident.clone(),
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
    match gst.lookup_skill_of_method(ident.node) {
        Some(skill) => call_skill_method(gst, skill, ident, arguments),
        None => Err(IE::FnErrMissingImplementation(ident)),
    }
}

fn call_skill_method<'a>(
    gst: &GlobalSymbolTable<'a>,
    skill: &'a str,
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
    let r#type = infer_type(gst, &first.node);
    match gst.lookup_method_impl((skill, method.node, r#type.clone())) {
        Some(MethodImpl::Source(fun)) => invoke_function(gst, fun, arguments),
        Some(MethodImpl::Native(fun)) => fun(arguments),
        None => Err(IE::TraitErrMissingDeclaration {
            r#type: Spanned::new(first.span.clone(), r#type),
            skill: Spanned::new(method.span, skill),
        }),
    }
}

pub fn invoke_function<'a>(
    gst: &GlobalSymbolTable<'a>,
    fun: &FunctionImplementation<'a>,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let parameters = &fun.parameters;
    let identifier = fun.identifier.clone();

    if arguments.len() > parameters.len() {
        return Err(IE::MoreArgumentsSuppliedToFunctionThanExpected(
            identifier,
            arguments,
            parameters.clone(),
        ));
    }

    let mut function_gst = gst.clone().scope();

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

pub fn eval_operation<'a>(
    gst: &GlobalSymbolTable<'a>,
    op: Spanned<B2Op<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let span = op.clone().span;
    let (skill, method) = op.skill();
    match op.inner() {
        B2OpInner::Postfix(expr, Postfix::Index(idx)) => {
            let r#type = infer_type(gst, expr);
            let expr = match eval_expr(gst, Spanned::new(span.clone(), expr.clone())) {
                Ok(x) => x,
                e => return e,
            };
            let idx = match eval_expr(gst, Spanned::new(span, idx.clone())) {
                Ok(x) => x,
                e => return e,
            };
            match gst.lookup_method_impl((skill, method, r#type.clone())) {
                Some(MethodImpl::Source(fun)) => invoke_function(&gst, fun, vec![expr, idx]),
                Some(MethodImpl::Native(fun)) => fun(vec![expr, idx]),
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(skill),
                }),
            }
        }
        B2OpInner::Postfix(expr, _) | B2OpInner::Prefix(UniOp::Neg, expr) => {
            let r#type = infer_type(gst, expr);
            let expr = match eval_expr(gst, Spanned::new(span, expr.clone())) {
                Ok(x) => x,
                e => return e,
            };
            match gst.lookup_method_impl((skill, method, r#type.clone())) {
                Some(MethodImpl::Source(fun)) => invoke_function(&gst, fun, vec![expr]),
                Some(MethodImpl::Native(fun)) => fun(vec![expr]),
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(skill),
                }),
            }
        }
        B2OpInner::Binary(l, _, r) => {
            let r#type = infer_type(gst, l);
            let l = match eval_expr(gst, Spanned::new(span.clone(), l.clone())) {
                Ok(x) => x,
                e => return e,
            };

            let r = match eval_expr(gst, Spanned::new(span, r.clone())) {
                Ok(x) => x,
                e => return e,
            };

            match gst.lookup_method_impl((skill, method, r#type.clone())) {
                Some(MethodImpl::Source(fun)) => invoke_function(&gst, fun, vec![l, r]),
                Some(MethodImpl::Native(fun)) => fun(vec![l, r]),
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(skill),
                }),
            }
        }
    }
}

pub fn eval_expr<'a>(
    gst: &GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let span = expr.clone().span;
    match expr.node {
        PExpr::Variable(ident) => match gst.lookup_var(ident) {
            Some(dcl) => eval_expr(gst, dcl.value.clone()),
            None => Err(IE::UndefinedVariable(Spanned { span, node: ident })),
        },
        PExpr::Group(inner) => eval_expr(gst, *inner),
        PExpr::FunctionCall {
            ident: identifier,
            arguments,
        } => call_function(gst, identifier, arguments),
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
        PExpr::Nil
        | PExpr::Literal(_)
        | PExpr::Tuple(_, _)
        | PExpr::List(_)
        | PExpr::Struct { .. }
        | PExpr::Enum { .. } => Ok(expr),
    }
}

pub fn assign<'a>(
    gst: GlobalSymbolTable<'a>,
    ident: &'a str,
    mut dcl: VariableDeclarationAssignment<'a>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    dcl.value = eval_expr(&gst, dcl.value)?;
    Ok(gst.insert_var_ass(ident, dcl))
}

#[derive(Debug)]
pub struct EvalError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

/// 1-based (line, column) of a byte offset into `src`; column counts chars.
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
        message: format!("could not parse '{}' as a statement or expression", line.trim()),
    })
}

use crate::interpreter::{
    gst::GlobalSymbolTable, gstate::{Completion, IE, IR},
};
use common::{
    consts::skills::INDEX_SKILL_KW, spanned::Spanned, types::{MonoType, Type},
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
};
use std::collections::HashMap;

pub enum InterpreterError<'a> {
    Foo(&'a str),
}

pub mod gst;
pub mod gstate;

fn nil<'a>() -> Completion<'a> {
    Completion::Normal(Spanned::empty(PExpr::Nil))
}

pub fn index_expr<'a>(
    gst: &GlobalSymbolTable<'a>,
    i: i32,
    indexee: Spanned<PExpr<'a>>,
    new_value: Spanned<PExpr<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match indexee.node {
        PExpr::Nil
        | PExpr::Literal(_)
        | PExpr::Op(_)
        | PExpr::Struct { .. }
        | PExpr::Enum { .. } => Err(IE::IndexingErrorInvalidIndexee { indexee }),

        /* NOTE: This changes the tree, technically, by removing the group, does
           it matter? I dont think so.
        */
        PExpr::Group(inner) => index_expr(gst, i, *inner, new_value),

        /* NOTE: Maybe stupid to allow this:
        LET (foo, bar, qaz) >< (1, (2, 3));

        But disallow this:

        LET qaz = (1, (2, 3))[2];

        This would be the "correct way"
        LET qaz = (1, (2, 3))[1][0];

        but idk.
        */
        PExpr::Tuple(l, r) => match i {
            0 => Ok(Spanned {
                span: indexee.span,
                node: PExpr::Tuple(Box::new(new_value), r),
            }),
            1 => Ok(Spanned {
                span: indexee.span,
                node: PExpr::Tuple(l, Box::new(new_value)),
            }),
            _ => Err(IE::IndexingErrorOutOfBounds {
                bounds: 2,
                index: i as isize,
            }),
        },

        PExpr::List(mut xs) => {
            let bounds = xs.len();
            if i < 0 || i as usize <= bounds {
                return Err(IE::IndexingErrorOutOfBounds {
                    index: i as isize,
                    bounds,
                });
            }
            xs[i as usize] = new_value;

            Ok(Spanned {
                span: indexee.span,
                node: PExpr::List(xs),
            })
        }

        PExpr::Variable(ident) => match gst.lookup_var(ident).cloned() {
            Some(VariableDeclarationAssignment { value, .. }) => {
                index_expr(gst, i, value, new_value)
            }
            None => Err(IE::MissingVariableDeclaration(Spanned {
                span: indexee.span,
                node: ident,
            })),
        },

        PExpr::FunctionCall {
            ident: identifier,
            arguments,
        } => invoke_function(gst, identifier, arguments)
            .and_then(|idxe| index_expr(gst, i, idxe, new_value)),

        PExpr::StructFieldAccessing {
            ident: identifier,
            field,
        } => {
            todo!("I think this is not implemented well enough")
        }
    }
}

fn assign<'a>(
    gst: GlobalSymbolTable<'a>,
    ident: &'a str,
    mut dcl: VariableDeclarationAssignment<'a>,
) -> Result<GlobalSymbolTable<'a>, IE<'a>> {
    dcl.value = eval_expr(&gst, dcl.value)?;
    Ok(gst.insert_var_ass(ident, dcl))
}

pub fn run_block<'a>(mut gst: GlobalSymbolTable<'a>, body: Vec<PStmt<'a>>) -> IR<'a, Completion<'a>> {
    let mut val = nil();
    for stmt in body {
        match interpret(gst, stmt) {
            IR::Ok { gst: g, val: v } if v.is_normal() => {
                gst = g;
                val = v;
            },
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
            reassignment,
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
        PStmt::ListReassignment {
            indexee,
            index,
            reassignment,
            new_value,
        } => {
            let indexee_type = infer_type(&gst, &indexee);
            let index_type = infer_type(&gst, &index);
            let r#type = Type::tuple(Spanned::empty(indexee_type), Spanned::empty(index_type));
            match gst.lookup_trait_impl((INDEX_SKILL_KW, r#type.clone())) {
                Some(_) => todo!(),
                None => IR::Err(IE::TraitErrMissingDeclaration { r#type: Spanned::empty(r#type), skill: Spanned::empty(INDEX_SKILL_KW) }),
            }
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
        PStmt::FunctionInvocation { ident, arguments } => {
            match invoke_function(&gst, ident, arguments) {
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
        PStmt::WhenStatement { ident, branches } => match gst.lookup_var(ident.node) {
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
                                                    acc.and_then(|(gst, _)| interpret(gst, stmt))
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
                                                    acc.and_then(|(gst, _)| interpret(gst, stmt))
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
                                            .fold(IR::Ok { gst, val: nil() }, move |acc, stmt| {
                                                acc.and_then(|(gst, _)| interpret(gst, stmt))
                                            })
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
                                            .fold(IR::Ok { gst, val: nil() }, move |acc, stmt| {
                                                acc.and_then(|(gst, _)| interpret(gst, stmt))
                                            })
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
    }
}

enum LoopStep {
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

fn eval_cond<'a>(
    gst: &GlobalSymbolTable<'a>,
    cond: &Spanned<PExpr<'a>>,
) -> Result<bool, IE<'a>> {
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
            gst: gst.insert_trait_decl((tdl.skill.node, tdl.identifier.clone().node), tdl),
            val: (),
        },
        Decl::EnumDecl(edl) => IR::Ok {
            gst: gst.insert_enum_decl(edl.identifier.node, edl),
            val: (),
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
                body.into_iter()
                    .fold(
                        IR::Ok {
                            gst: gst.scope(),
                            val: (),
                        },
                        move |gst_p, stmt| {
                            gst_p.and_then(|(gst_q, _)| interpret(gst_q, stmt).map(|_| ()))
                        },
                    )
                    .and_then(|(gst, val)| IR::Ok {
                        gst: gst.drop_scope(),
                        val,
                    })
            }
            None => IR::Err(IE::FnErrMissingDeclaration(identifier)),
        },
        Impl::TraitImpl(til) => match gst.lookup_trait_decl((til.skill_identifier.node, til.type_identifier.clone().node)) {
            Some(_) => IR::Ok {
                gst: gst.insert_trait_impl((til.skill_identifier.node, til.type_identifier.clone().node), til),
                val: (),
            },
            None => IR::Err(IE::TraitErrMissingDeclaration {
                r#type: til.type_identifier,
                skill:  til.skill_identifier
            }),
        },
    }
}

pub fn import_module<'a>(gst: GlobalSymbolTable<'a>, import: Import<'a>) -> IR<'a, ()> {
    todo!("Implement imports of modules in the interpreter")
}

pub fn unpack_expr<'a>(
    gst: &GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
) -> Result<Vec<Spanned<PExpr<'a>>>, IE<'a>> {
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
            None => Err(IE::UndefinedVariable(Spanned {
                span: expr.span,
                node: var,
            })),
        },
        PExpr::Group(inner) => unpack_expr(gst, *inner),
        PExpr::FunctionCall {
            ident: identifier,
            arguments,
        } => unpack_expr(gst, invoke_function(&gst, identifier, arguments)?),
        PExpr::Op(b2_op) => Ok(vec![eval_operation(&gst, *b2_op)?]),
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

fn spanned_type<'a>(gst: &GlobalSymbolTable<'a>, e: &Spanned<PExpr<'a>>) -> Spanned<Type<'a>> {
    Spanned {
        span: e.span.clone(),
        node: infer_type(gst, e),
    }
}

fn infer_type<'a>(gst: &GlobalSymbolTable<'a>, value: &PExpr<'a>) -> Type<'a> {
    match value {
        PExpr::Nil => Type::nil(),
        PExpr::Literal(primitive) => match primitive {
            Primitive::Int(_) => Type::int(),
            Primitive::Float(_) => Type::float(),
            Primitive::Str(_) => Type::str(),
            Primitive::Bool(_) => Type::bool(),
        },
        PExpr::Tuple(fst, snd) => Type::tuple(spanned_type(gst, fst), spanned_type(gst, snd)),
        PExpr::List(xs) => Type::list(xs.first().map(|x| spanned_type(gst, x)).unwrap_or_default()),
        PExpr::Variable(var) => match gst.lookup_var(var) {
            Some(var) => var
                .variable_type
                .as_ref()
                .map(|t| t.node.clone())
                .unwrap_or_else(|| infer_type(gst, &var.value)),
            None => todo!(),
        },
        PExpr::Group(inner) => infer_type(gst, inner),
        PExpr::FunctionCall { arguments, .. } => {
            let xs = arguments
                .iter()
                .map(|x| spanned_type(gst, x))
                .collect::<Vec<_>>();
            let nil = || Spanned::empty(Type::nil());
            match xs.as_slice() {
                [] => Type::fun(nil(), nil()),
                [x] => Type::fun(x.clone(), nil()),
                [x, y] => Type::fun(x.clone(), y.clone()),
                xs => {
                    TypeParser::fold_funs(xs.to_vec()).unwrap_or_else(|_| Type::fun(nil(), nil()))
                }
            }
        }
        PExpr::Op(b2_op) => match b2_op.inner() {
            B2OpInner::Prefix(o, x) => match o {
                UniOp::Neg => infer_type(gst, x),
            },
            B2OpInner::Postfix(x, o) => match o {
                Postfix::Incr | Postfix::Decr | Postfix::Index(_) => infer_type(gst, x),
            },
            B2OpInner::Binary(l, o, r) => match o {
                BinOp::Mul | BinOp::Sub | BinOp::Add => {
                    match (infer_type(gst, l), infer_type(gst, r)) {
                        (Type::Mono(MonoType::Str), Type::Mono(_)) => Type::str(),
                        (Type::Mono(_), Type::Mono(MonoType::Str)) => Type::str(),
                        (Type::Mono(MonoType::Float), Type::Mono(_)) => Type::float(),
                        (Type::Mono(_), Type::Mono(MonoType::Float)) => Type::float(),
                        (l, _) => l,
                    }
                }
                BinOp::Mod => Type::int(),
                BinOp::Div | BinOp::Pow => match (infer_type(gst, l), infer_type(gst, r)) {
                    (Type::Mono(MonoType::Float), Type::Mono(_)) => Type::float(),
                    (Type::Mono(_), Type::Mono(MonoType::Float)) => Type::float(),
                    (l, _) => l,
                },
                BinOp::Eq
                | BinOp::Geq
                | BinOp::Gt
                | BinOp::Leq
                | BinOp::Lt
                | BinOp::Neq
                | BinOp::And
                | BinOp::Or => Type::bool(),
            },
        },
        PExpr::Struct { ident, .. } => Type::var(ident.clone()),
        PExpr::StructFieldAccessing { ident, field } => gst
            .lookup_struct_decl(ident.node)
            .and_then(|d| d.fields.get(field))
            .map(|t| t.node.clone())
            .unwrap_or_default(),
        PExpr::Enum {
            ident, instance, ..
        } => Type::r#enum(ident.clone(), instance.clone()),
    }
}

fn invoke_function<'a>(
    gst: &GlobalSymbolTable<'a>,
    identifier: Spanned<&'a str>,
    arguments: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let fun = gst
        .lookup_fn_impl(identifier.node)
        .ok_or_else(|| IE::FnErrMissingImplementation(identifier.clone()))?;

    let parameters = &fun.parameters;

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
                // Evaluate in the caller's scope, not the callee's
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

fn eval_operation<'a>(
    gst: &GlobalSymbolTable<'a>,
    op: B2Op<'a>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
   match op.inner() {
        B2OpInner::Prefix(UniOp::Neg, expr) => {
            let skill = UniOp::Neg.skill();
            let r#type = infer_type(gst, expr);
            match gst.lookup_trait_impl((skill, r#type.clone())) {
                Some(TraitImpl { body, .. }) => match (IR::Ok { gst: gst.clone(), val: nil() })
                    .scope(|(gst_p, _)|
                    run_block(gst_p, body.clone())
                ) {
                    IR::Ok {  val, .. } => Ok(val.inner_or_nil()),
                    IR::Err(e) => Err(e)
                },
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(UniOp::Neg.skill()),
                })
            }
        },
        B2OpInner::Postfix(expr, Postfix::Index(idx)) => {
            let skill = Postfix::Index(PExpr::Nil).skill();
            let r#type = infer_type(gst, expr);
            match gst.lookup_trait_impl((skill, r#type.clone())) {
                Some(TraitImpl { body, .. }) => match (IR::Ok { gst: gst.clone(), val: nil() })
                    .scope(|(gst_p, _)| {
                        match assign(gst_p, skill, VariableDeclarationAssignment { identifier: Spanned::empty(skill), variable_type: None, value: Spanned::empty(idx.clone()) }) {
                            Ok(gst_p) => run_block(gst_p, body.clone()),
                            Err(err) => IR::Err(err),
                        }
                    }
                ) {
                    IR::Ok {  val, .. } => Ok(val.inner_or_nil()),
                    IR::Err(e) => Err(e)
                },
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(Postfix::Decr.skill()),
                })
            }
        },
        B2OpInner::Postfix(expr, op) => {
            let skill = op.skill();
            let r#type = infer_type(gst, expr);
            match gst.lookup_trait_impl((skill, r#type.clone())) {
                Some(TraitImpl { body, .. }) => match (IR::Ok { gst: gst.clone(), val: nil() })
                    .scope(|(gst_p, _)|
                    run_block(gst_p, body.clone())
                ) {
                    IR::Ok {  val, .. } => Ok(val.inner_or_nil()),
                    IR::Err(e) => Err(e)
                },
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(skill),
                })
            }
        },
        B2OpInner::Binary(l, op, r) => {
            let skill = op.skill();
            let l_type = infer_type(gst, l);
            let r_type = infer_type(gst, r);
            let r#type = Type::tuple(Spanned::empty(l_type), Spanned::empty(r_type));
            match gst.lookup_trait_impl((skill, r#type.clone())) {
                Some(TraitImpl { body, .. }) => match (IR::Ok { gst: gst.clone(), val: nil() })
                    .scope(|(gst_p, _)| run_block(gst_p, body.clone())
                ) {
                    IR::Ok {  val, .. } => Ok(val.inner_or_nil()),
                    IR::Err(e) => Err(e)
                },
                None => Err(IE::TraitErrMissingDeclaration {
                    r#type: Spanned::empty(r#type),
                    skill: Spanned::empty(op.skill()),
                })
            }
        }
   }
}

fn eval_expr<'a>(
    gst: &GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match expr.node {
        PExpr::Variable(ident) => match gst.lookup_var(ident) {
            Some(dcl) => eval_expr(gst, dcl.value.clone()),
            None => Err(IE::UndefinedVariable(Spanned {
                span: expr.span,
                node: ident,
            })),
        },
        PExpr::Group(inner) => eval_expr(gst, *inner),
        PExpr::FunctionCall {
            ident: identifier,
            arguments,
        } => invoke_function(gst, identifier, arguments),
        PExpr::Op(op) => eval_operation(gst, *op),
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

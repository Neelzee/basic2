use crate::{
    common::utils::{infer_type, nil},
    interpreter::{
        eval_expr,
        gst::GlobalSymbolTable,
        gstate::{Completion, IE, IR},
        interpret,
    },
};
use common::spanned::Spanned;
use parser::{
    common::primitive::Primitive,
    pexpr::PExpr,
    pstmt::{PStmt, decls::variants::VariableDeclarationAssignment, when_match::WhenMatch},
};

pub type Binding<'a> = (Spanned<&'a str>, Spanned<PExpr<'a>>);

pub fn interpret_when<'a>(
    gst: GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
    branches: Vec<(WhenMatch<'a>, Vec<PStmt<'a>>)>,
) -> IR<'a, Completion<'a>> {
    let subject = match eval_deep(&gst, expr) {
        Ok(v) => v,
        Err(e) => return IR::Err(e),
    };

    for (pat, body) in branches {
        let Some(binds) = match_pattern(&gst, &pat, &subject) else {
            continue;
        };

        let mut inner = binds
            .into_iter()
            .fold(gst.clone().scope(), |g, (name, value)| {
                g.insert_var_ass(
                    name.node,
                    VariableDeclarationAssignment {
                        identifier: name,
                        variable_type: None,
                        value,
                    },
                )
            });

        if let Some(guard) = guard_of(&pat) {
            match eval_expr(&inner, guard.clone()) {
                Ok(Spanned {
                    node: PExpr::Literal(Primitive::Bool(true)),
                    ..
                }) => {}
                Ok(Spanned {
                    node: PExpr::Literal(Primitive::Bool(false)),
                    ..
                }) => continue,
                Ok(_) => return IR::Err(IE::WhenGuardNotBool),
                Err(e) => return IR::Err(e),
            }
        }

        let mut val = nil();
        for stmt in body {
            match interpret(inner, stmt) {
                IR::Ok { gst, val: v } => {
                    inner = gst;
                    val = v;
                    if !val.is_normal() {
                        break;
                    }
                }
                IR::Err(e) => return IR::Err(e),
            }
        }
        return IR::Ok {
            gst: inner.drop_scope(),
            val,
        };
    }

    IR::Ok { gst, val: nil() }
}

fn eval_deep<'a>(
    gst: &GlobalSymbolTable<'a>,
    expr: Spanned<PExpr<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let Spanned { span, node } = eval_expr(gst, expr)?;
    let node = match node {
        PExpr::Tuple(a, b) => PExpr::Tuple(
            Box::new(eval_deep(gst, *a)?),
            Box::new(eval_deep(gst, *b)?),
        ),
        PExpr::List(xs) => PExpr::List(
            xs.into_iter()
                .map(|x| eval_deep(gst, x))
                .collect::<Result<_, _>>()?,
        ),
        PExpr::Enum {
            ident,
            instance,
            values,
        } => PExpr::Enum {
            ident,
            instance,
            values: values
                .into_iter()
                .map(|x| eval_deep(gst, x))
                .collect::<Result<_, _>>()?,
        },
        other => other,
    };
    Ok(Spanned { span, node })
}

pub fn match_pattern<'a>(
    gst: &GlobalSymbolTable<'a>,
    pat: &WhenMatch<'a>,
    val: &Spanned<PExpr<'a>>,
) -> Option<Vec<Binding<'a>>> {
    let mut binds = Vec::new();
    let matched = match (pat, &val.node) {
        (WhenMatch::EmptyList { .. }, PExpr::List(xs)) => xs.is_empty(),

        (WhenMatch::Singleton { ident, .. }, PExpr::List(xs)) if xs.len() == 1 => {
            binds.push((ident.clone(), xs[0].clone()));
            true
        }

        (
            WhenMatch::VariadicList {
                idents, remainder, ..
            },
            PExpr::List(xs),
        ) => {
            let fits = match remainder {
                Some(_) => xs.len() >= idents.len(),
                None => xs.len() == idents.len(),
            };
            if fits {
                let (head, tail) = xs.split_at(idents.len());
                binds.extend(idents.iter().cloned().zip(head.iter().cloned()));
                if let Some(rest) = remainder {
                    binds.push((
                        rest.clone(),
                        Spanned::new(val.span.clone(), PExpr::List(tail.to_vec())),
                    ));
                }
            }
            fits
        }

        (WhenMatch::TupleBranch { fst, snd, .. }, PExpr::Tuple(a, b)) => {
            match_expr(fst, a, &mut binds) && match_expr(snd, b, &mut binds)
        }

        (WhenMatch::EnumBranch { r#enum, .. }, PExpr::Enum { .. }) => {
            match_expr(r#enum, val, &mut binds)
        }

        (WhenMatch::Literal { value, .. }, PExpr::Literal(v)) => value == v,

        (WhenMatch::CatchAll { ident, .. }, _) => {
            if ident.node != "_" {
                binds.push((ident.clone(), val.clone()));
            }
            true
        }

        (WhenMatch::Type { b2_type, .. }, v) => infer_type(gst, v) == b2_type.node,

        (WhenMatch::StructField { fields, .. }, PExpr::Struct {
            field_implementations,
            ..
        }) => fields.iter().all(|f| match field_implementations.get(f) {
            Some(v) => {
                binds.push((f.clone(), v.clone()));
                true
            }
            None => false,
        }),

        _ => false,
    };
    matched.then_some(binds)
}

fn match_expr<'a>(
    pat: &PExpr<'a>,
    val: &Spanned<PExpr<'a>>,
    binds: &mut Vec<Binding<'a>>,
) -> bool {
    match (pat, &val.node) {
        (PExpr::Variable("_"), _) => true,
        (PExpr::Variable(name), _) => {
            binds.push((Spanned::empty(*name), val.clone()));
            true
        }
        (PExpr::Group(inner), _) => match_expr(&inner.node, val, binds),
        (PExpr::Nil, PExpr::Nil) => true,
        (PExpr::Literal(p), PExpr::Literal(v)) => p == v,
        (PExpr::Tuple(pa, pb), PExpr::Tuple(a, b)) => {
            match_expr(&pa.node, a, binds) && match_expr(&pb.node, b, binds)
        }
        (PExpr::List(ps), PExpr::List(xs)) => {
            ps.len() == xs.len() && ps.iter().zip(xs).all(|(p, x)| match_expr(&p.node, x, binds))
        }
        (
            PExpr::Enum {
                ident,
                instance,
                values: ps,
            },
            PExpr::Enum {
                ident: v_ident,
                instance: v_instance,
                values: xs,
            },
        ) => {
            ident.node == v_ident.node
                && instance.node == v_instance.node
                && ps.len() == xs.len()
                && ps.iter().zip(xs).all(|(p, x)| match_expr(&p.node, x, binds))
        }
        _ => false,
    }
}

pub fn guard_of<'p, 'a>(pat: &'p WhenMatch<'a>) -> Option<&'p Spanned<PExpr<'a>>> {
    match pat {
        WhenMatch::EmptyList { condition }
        | WhenMatch::Singleton { condition, .. }
        | WhenMatch::VariadicList { condition, .. }
        | WhenMatch::TupleBranch { condition, .. }
        | WhenMatch::EnumBranch { condition, .. }
        | WhenMatch::Literal { condition, .. }
        | WhenMatch::CatchAll { condition, .. }
        | WhenMatch::Type { condition, .. }
        | WhenMatch::StructField { condition, .. } => condition.as_ref(),
    }
}

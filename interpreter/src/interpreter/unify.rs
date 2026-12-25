use crate::interpreter::{gst::GlobalSymbolTable, knows_skill};
use common::{
    identifier::Identifier,
    spanned::Spanned,
    types::{GenericArg, MonoType, PolyType, Type},
};
use std::collections::HashMap;

pub type Declared<'a> = [(Spanned<&'a str>, Vec<Spanned<&'a str>>)];
pub type Bindings<'a> = HashMap<&'a str, Type<'a>>;

#[derive(Debug)]
pub enum Mismatch<'a> {
    Types,
    BoundNotMet {
        generic: Spanned<&'a str>,
        skill: Spanned<&'a str>,
        actual: Type<'a>,
    },
    Conflict {
        generic: Spanned<&'a str>,
        bound_to: Type<'a>,
        actual: Type<'a>,
    },
}

pub fn skill_key<'a>(ty: &Type<'a>) -> Type<'a> {
    match ty {
        Type::Mono(MonoType::EnumVariant(ident, _) | MonoType::TypeVarGen { ident, .. }) => {
            Type::enum_type(ident.identifier())
        }
        other => other.clone().dispatch_key(),
    }
}

fn named<'a>(ty: &MonoType<'a>) -> Option<Identifier<'a>> {
    match ty {
        MonoType::EnumType(id) | MonoType::StructType(id) => Some(id.node),
        MonoType::EnumVariant(id, _) | MonoType::TypeVarGen { ident: id, .. } => {
            Some(id.node.identifier())
        }
        _ => None,
    }
}

fn is_wildcard(ty: &Type) -> bool {
    matches!(ty, Type::Mono(MonoType::Wildcard))
}

fn merge<'a>(gst: &GlobalSymbolTable<'a>, a: &Type<'a>, b: &Type<'a>) -> Option<Type<'a>> {
    if is_wildcard(a) {
        return Some(b.clone());
    }
    if is_wildcard(b) {
        return Some(a.clone());
    }
    match (a, b) {
        (Type::Poly(PolyType::List(x)), Type::Poly(PolyType::List(y))) => {
            Some(Type::list(merge_spanned(gst, x, y)?))
        }
        (
            Type::Poly(PolyType::Tuple { fst: af, snd: asd }),
            Type::Poly(PolyType::Tuple { fst: bf, snd: bsd }),
        ) => Some(Type::tuple(
            merge_spanned(gst, af, bf)?,
            merge_spanned(gst, asd, bsd)?,
        )),
        (
            Type::Poly(PolyType::FnType {
                input: ai,
                output: ao,
            }),
            Type::Poly(PolyType::FnType {
                input: bi,
                output: bo,
            }),
        ) => Some(Type::fun(
            merge_spanned(gst, ai, bi)?,
            merge_spanned(gst, ao, bo)?,
        )),
        (
            Type::Mono(MonoType::TypeVarGen {
                ident: ai,
                generics: aa,
            }),
            Type::Mono(MonoType::TypeVarGen {
                ident: bi,
                generics: ba,
            }),
        ) if ai.node == bi.node && aa.len() == ba.len() => {
            let generics = aa
                .iter()
                .zip(ba)
                .map(|(x, y)| {
                    let ty = merge_spanned(gst, &x.ty, &y.ty)?;
                    Some(GenericArg::new(ty, x.bound.clone()))
                })
                .collect::<Option<_>>()?;
            Some(Type::Mono(MonoType::TypeVarGen {
                ident: ai.clone(),
                generics,
            }))
        }
        _ => unify(gst, &[], a, b, &mut Bindings::new())
            .ok()
            .map(|_| a.clone()),
    }
}

fn merge_spanned<'a>(
    gst: &GlobalSymbolTable<'a>,
    a: &Spanned<Type<'a>>,
    b: &Spanned<Type<'a>>,
) -> Option<Spanned<Type<'a>>> {
    Some(Spanned::new(a.span.clone(), merge(gst, &a.node, &b.node)?))
}

fn bind<'a>(
    gst: &GlobalSymbolTable<'a>,
    declared: &Declared<'a>,
    name: &Spanned<&'a str>,
    actual: &Type<'a>,
    bindings: &mut Bindings<'a>,
) -> Result<(), Mismatch<'a>> {
    let Some((_, bounds)) = declared.iter().find(|(g, _)| g.node == name.node) else {
        return Ok(());
    };
    if let Some(bound_to) = bindings.get(name.node).cloned() {
        return match merge(gst, &bound_to, actual) {
            Some(merged) => {
                bindings.insert(name.node, merged);
                Ok(())
            }
            None => Err(Mismatch::Conflict {
                generic: name.clone(),
                bound_to,
                actual: actual.clone(),
            }),
        };
    }
    for skill in bounds {
        if !knows_skill(gst, actual, skill.node) {
            return Err(Mismatch::BoundNotMet {
                generic: name.clone(),
                skill: skill.clone(),
                actual: actual.clone(),
            });
        }
    }
    bindings.insert(name.node, actual.clone());
    Ok(())
}

pub fn unify<'a>(
    gst: &GlobalSymbolTable<'a>,
    declared: &Declared<'a>,
    expected: &Type<'a>,
    actual: &Type<'a>,
    bindings: &mut Bindings<'a>,
) -> Result<(), Mismatch<'a>> {
    if is_wildcard(expected) || is_wildcard(actual) {
        return Ok(());
    }
    match (expected, actual) {
        (Type::Mono(MonoType::Generic(name)), _) => bind(gst, declared, name, actual, bindings),
        (Type::Mono(MonoType::SelfType), Type::Mono(_)) => Ok(()),
        (
            Type::Mono(expected @ (MonoType::EnumType(_) | MonoType::TypeVarGen { .. })),
            Type::Mono(MonoType::EnumVariant(kind, _)),
        ) if named(expected) == Some(kind.node.identifier()) => Ok(()),
        (
            Type::Mono(expected @ (MonoType::EnumVariant(..) | MonoType::EnumType(_))),
            Type::Mono(kind @ (MonoType::EnumVariant(..) | MonoType::TypeVarGen { .. })),
        ) if named(expected).is_some() && named(expected) == named(kind) => Ok(()),
        (
            Type::Mono(expected @ (MonoType::StructType(_) | MonoType::TypeVarGen { .. })),
            Type::Mono(actual @ MonoType::StructType(_)),
        ) if named(expected).is_some() && named(expected) == named(actual) => Ok(()),
        (
            Type::Mono(MonoType::TypeVarGen {
                ident: expected_ident,
                generics: expected_args,
            }),
            Type::Mono(MonoType::TypeVarGen {
                ident: actual_ident,
                generics: actual_args,
            }),
        ) if expected_ident.node == actual_ident.node
            && expected_args.len() == actual_args.len() =>
        {
            expected_args
                .iter()
                .zip(actual_args)
                .try_for_each(|(e, a)| unify(gst, declared, &e.ty.node, &a.ty.node, bindings))
        }
        (Type::Mono(expected), Type::Mono(actual)) if expected == actual => Ok(()),
        (Type::Poly(PolyType::List(expected)), Type::Poly(PolyType::List(actual))) => {
            unify(gst, declared, &expected.node, &actual.node, bindings)
        }
        (
            Type::Poly(PolyType::Tuple {
                fst: expected_fst,
                snd: expected_snd,
            }),
            Type::Poly(PolyType::Tuple {
                fst: actual_fst,
                snd: actual_snd,
            }),
        ) => {
            unify(
                gst,
                declared,
                &expected_fst.node,
                &actual_fst.node,
                bindings,
            )?;
            unify(
                gst,
                declared,
                &expected_snd.node,
                &actual_snd.node,
                bindings,
            )
        }
        (
            Type::Poly(PolyType::FnType {
                input: expected_input,
                output: expected_output,
            }),
            Type::Poly(PolyType::FnType {
                input: actual_input,
                output: actual_output,
            }),
        ) => {
            unify(
                gst,
                declared,
                &expected_input.node,
                &actual_input.node,
                bindings,
            )?;
            unify(
                gst,
                declared,
                &expected_output.node,
                &actual_output.node,
                bindings,
            )
        }
        _ => Err(Mismatch::Types),
    }
}

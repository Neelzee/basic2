use crate::interpreter::{gst::GlobalSymbolTable, type_knows_skill};
use common::{
    spanned::Spanned,
    types::{MonoType, PolyType, Type},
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

fn skill_key<'a>(ty: &Type<'a>) -> Type<'a> {
    match ty {
        Type::Mono(MonoType::EnumVariant(ident, _)) => Type::enum_type(ident.clone()),
        other => other.clone().dispatch_key(),
    }
}

fn is_wildcard(ty: &Type) -> bool {
    matches!(ty, Type::Mono(MonoType::SentinelType))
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
        return unify(gst, &[], &bound_to, actual, &mut Bindings::new()).map_err(|_| {
            Mismatch::Conflict {
                generic: name.clone(),
                bound_to,
                actual: actual.clone(),
            }
        });
    }
    let key = skill_key(actual);
    for skill in bounds {
        if !type_knows_skill(gst, &key, skill.node) {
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
            Type::Mono(MonoType::EnumType(expected) | MonoType::TypeVarGen { ident: expected, .. }),
            Type::Mono(MonoType::EnumVariant(kind, _)),
        ) if expected.node == kind.node => Ok(()),
        (
            Type::Mono(MonoType::EnumVariant(expected, _)),
            Type::Mono(MonoType::EnumVariant(kind, _)),
        ) if expected.node == kind.node => Ok(()),
        (
            Type::Mono(MonoType::StructType(expected) | MonoType::TypeVarGen { ident: expected, .. }),
            Type::Mono(MonoType::StructType(actual)),
        ) if expected.node == actual.node => Ok(()),
        (
            Type::Mono(MonoType::TypeVarGen {
                ident: expected_ident,
                generics: expected_args,
            }),
            Type::Mono(MonoType::TypeVarGen {
                ident: actual_ident,
                generics: actual_args,
            }),
        ) if expected_ident.node == actual_ident.node && expected_args.len() == actual_args.len() => {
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
            unify(gst, declared, &expected_fst.node, &actual_fst.node, bindings)?;
            unify(gst, declared, &expected_snd.node, &actual_snd.node, bindings)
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
            unify(gst, declared, &expected_input.node, &actual_input.node, bindings)?;
            unify(gst, declared, &expected_output.node, &actual_output.node, bindings)
        }
        _ => Err(Mismatch::Types),
    }
}

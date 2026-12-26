use crate::interpreter::{gst::GlobalSymbolTable, gstate::IE};
use common::{
    identifier::{Identifier, Reference},
    spanned::Spanned,
    types::{GenericArg, MonoType, PolyType, Type},
};
use parser::pstmt::{
    FunDeclComps,
    decls::{
        Decl,
        variants::{
            EnumDeclaration, FunctionDeclaration, StructDeclaration, TraitDecl, TypeAlias,
            VariableDeclaration, VariableDeclarationAssignment,
        },
    },
    impls::{Impl, TraitImpl},
};

type Generics<'a> = [(Spanned<&'a str>, Vec<Spanned<&'a str>>)];

#[derive(Clone, Copy)]
enum Own<'a> {
    Nothing,
    Struct(&'a str, Identifier<'a>),
    Enum(&'a str, Identifier<'a>),
    Skill(&'a str),
}

#[derive(Clone, Copy)]
struct Mode<'a> {
    own: Own<'a>,
    unknown_is_generic: bool,
}

impl<'a> Mode<'a> {
    const DECL: Self = Self {
        own: Own::Nothing,
        unknown_is_generic: false,
    };

    const IMPL_HEAD: Self = Self {
        own: Own::Nothing,
        unknown_is_generic: true,
    };

    fn owning(own: Own<'a>) -> Self {
        Self {
            own,
            unknown_is_generic: false,
        }
    }
}

fn names_a_skill<'a>(gst: &GlobalSymbolTable<'a>, own: Own<'a>, id: &Spanned<&'a str>) -> bool {
    matches!(own, Own::Skill(name) if name == id.node) || gst.lookup_trait_decl(id.node).is_some()
}

fn lookup_name<'a>(
    gst: &GlobalSymbolTable<'a>,
    own: Own<'a>,
    id: &Spanned<&'a str>,
) -> Option<Type<'a>> {
    let canonical = |name: Identifier<'a>| Spanned::new(id.span.clone(), name);
    match own {
        Own::Struct(name, canon) if name == id.node => {
            return Some(Type::r#struct(canonical(canon)));
        }
        Own::Enum(name, canon) if name == id.node => {
            return Some(Type::enum_type(canonical(canon)));
        }
        _ => {}
    }
    if let Some(decl) = gst.lookup_struct_decl(id.node) {
        return Some(Type::r#struct(canonical(decl.canonical())));
    }
    if let Some(decl) = gst.lookup_enum_decl(id.node) {
        return Some(Type::enum_type(canonical(decl.canonical())));
    }
    gst.lookup_type_decl(id.node)
        .map(|alias| alias.b2_type.node.clone())
}

fn resolve_type<'a>(
    gst: &GlobalSymbolTable<'a>,
    mode: Mode<'a>,
    ty: Type<'a>,
) -> Result<Type<'a>, IE<'a>> {
    match ty {
        Type::Mono(MonoType::TypeVar(ref id)) if names_a_skill(gst, mode.own, id) => Ok(ty),
        Type::Mono(MonoType::TypeVarGen { ident: ref id, .. })
            if names_a_skill(gst, mode.own, &id.bare()) =>
        {
            Ok(ty)
        }
        Type::Mono(MonoType::TypeVar(id)) => match lookup_name(gst, mode.own, &id) {
            Some(resolved) => Ok(resolved),
            None if mode.unknown_is_generic => Ok(Type::generic(id)),
            None => Err(IE::UnknownType(id)),
        },
        Type::Mono(MonoType::TypeVarGen { ident, generics }) => {
            let ident = match lookup_name(gst, mode.own, &ident.bare()) {
                None => return Err(IE::UnknownType(ident.bare())),
                Some(Type::Mono(
                    MonoType::StructType(canonical) | MonoType::EnumType(canonical),
                )) => Spanned::new(canonical.span, Reference::Resolved(canonical.node)),
                Some(_) => ident,
            };
            let generics = generics
                .into_iter()
                .map(|arg| {
                    let GenericArg { ty, bound } = arg;
                    Ok(GenericArg::new(
                        resolve_spanned(gst, mode, ty)?,
                        bound.map(|bound| resolve_bound(gst, bound)),
                    ))
                })
                .collect::<Result<_, IE<'a>>>()?;
            Ok(Type::Mono(MonoType::TypeVarGen { ident, generics }))
        }
        Type::Poly(poly) => Ok(Type::Poly(match poly {
            PolyType::List(inner) => PolyType::List(resolve_boxed(gst, mode, inner)?),
            PolyType::Tuple { fst, snd } => PolyType::Tuple {
                fst: resolve_boxed(gst, mode, fst)?,
                snd: resolve_boxed(gst, mode, snd)?,
            },
            PolyType::FnType { input, output } => PolyType::FnType {
                input: resolve_boxed(gst, mode, input)?,
                output: resolve_boxed(gst, mode, output)?,
            },
        })),
        other => Ok(other),
    }
}

fn resolve_boxed<'a>(
    gst: &GlobalSymbolTable<'a>,
    mode: Mode<'a>,
    t: Box<Spanned<Type<'a>>>,
) -> Result<Box<Spanned<Type<'a>>>, IE<'a>> {
    Ok(Box::new(resolve_spanned(gst, mode, *t)?))
}

fn resolve_spanned<'a>(
    gst: &GlobalSymbolTable<'a>,
    mode: Mode<'a>,
    t: Spanned<Type<'a>>,
) -> Result<Spanned<Type<'a>>, IE<'a>> {
    let Spanned { span, node } = t;
    Ok(Spanned::new(span, resolve_type(gst, mode, node)?))
}

fn resolve_all<'a>(
    gst: &GlobalSymbolTable<'a>,
    mode: Mode<'a>,
    ts: Vec<Spanned<Type<'a>>>,
) -> Result<Vec<Spanned<Type<'a>>>, IE<'a>> {
    ts.into_iter()
        .map(|t| resolve_spanned(gst, mode, t))
        .collect()
}

fn resolve_bound<'a>(gst: &GlobalSymbolTable<'a>, bound: Spanned<&'a str>) -> Spanned<&'a str> {
    match gst.lookup_trait_decl(bound.node).map(TraitDecl::canonical) {
        Some(skill) if skill.module.is_some() => {
            let text: &'a str = Box::leak(skill.to_string().into_boxed_str());
            Spanned::new(bound.span, text)
        }
        _ => bound,
    }
}

fn resolve_generics<'a>(
    gst: &GlobalSymbolTable<'a>,
    generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
) -> Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)> {
    generics
        .into_iter()
        .map(|(name, bounds)| {
            let bounds = bounds
                .into_iter()
                .map(|bound| resolve_bound(gst, bound))
                .collect();
            (name, bounds)
        })
        .collect()
}

fn check_generics<'a>(gst: &GlobalSymbolTable<'a>, generics: &Generics<'a>) -> Result<(), IE<'a>> {
    for (name, _) in generics {
        let taken = gst.lookup_struct_decl(name.node).is_some()
            || gst.lookup_enum_decl(name.node).is_some()
            || gst.lookup_type_decl(name.node).is_some();
        if taken {
            return Err(IE::GenericShadowsType(name.clone()));
        }
    }
    Ok(())
}

fn resolve_fn_decl<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: FunctionDeclaration<'a>,
) -> Result<FunctionDeclaration<'a>, IE<'a>> {
    check_generics(gst, &decl.generics)?;
    let generics = resolve_generics(gst, decl.generics.clone());
    Ok(FunctionDeclaration {
        generics,
        parameters: resolve_all(gst, Mode::DECL, decl.parameters)?,
        return_type: decl
            .return_type
            .map(|r| resolve_spanned(gst, Mode::DECL, r))
            .transpose()?,
        ..decl
    })
}

fn resolve_fun_decl_comps<'a>(
    gst: &GlobalSymbolTable<'a>,
    mode: Mode<'a>,
    comps: FunDeclComps<'a>,
) -> Result<FunDeclComps<'a>, IE<'a>> {
    let (identifier, generics, parameters, return_type) = comps;
    check_generics(gst, &generics)?;
    Ok((
        identifier,
        resolve_generics(gst, generics),
        resolve_all(gst, mode, parameters)?,
        return_type
            .map(|r| resolve_spanned(gst, mode, r))
            .transpose()?,
    ))
}

fn resolve_struct<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: StructDeclaration<'a>,
) -> Result<StructDeclaration<'a>, IE<'a>> {
    check_generics(gst, &decl.generics)?;
    let mode = Mode::owning(Own::Struct(
        decl.identifier.node,
        gst.declared_name(decl.identifier.node),
    ));
    let fields = decl
        .fields
        .into_iter()
        .map(|(field, ty)| Ok((field, resolve_spanned(gst, mode, ty)?)))
        .collect::<Result<_, IE<'a>>>()?;
    Ok(StructDeclaration {
        fields,
        generics: resolve_generics(gst, decl.generics.clone()),
        ..decl
    })
}

fn resolve_enum<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: EnumDeclaration<'a>,
) -> Result<EnumDeclaration<'a>, IE<'a>> {
    check_generics(gst, &decl.generics)?;
    let mode = Mode::owning(Own::Enum(
        decl.identifier.node,
        gst.declared_name(decl.identifier.node),
    ));
    let enumerations = decl
        .enumerations
        .into_iter()
        .map(|(variant, payloads)| Ok((variant, resolve_all(gst, mode, payloads)?)))
        .collect::<Result<_, IE<'a>>>()?;
    Ok(EnumDeclaration {
        enumerations,
        generics: resolve_generics(gst, decl.generics.clone()),
        ..decl
    })
}

fn resolve_alias<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: TypeAlias<'a>,
) -> Result<TypeAlias<'a>, IE<'a>> {
    check_generics(gst, &decl.generics)?;
    Ok(TypeAlias {
        b2_type: resolve_spanned(gst, Mode::DECL, decl.b2_type)?,
        generics: resolve_generics(gst, decl.generics.clone()),
        ..decl
    })
}

fn resolve_trait<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: TraitDecl<'a>,
) -> Result<TraitDecl<'a>, IE<'a>> {
    check_generics(gst, &decl.generics)?;
    let mode = Mode::owning(Own::Skill(decl.identifier.node));
    let decls = decl
        .decls
        .into_iter()
        .map(|comps| resolve_fun_decl_comps(gst, mode, comps))
        .collect::<Result<_, _>>()?;
    Ok(TraitDecl {
        decls,
        generics: resolve_generics(gst, decl.generics.clone()),
        ..decl
    })
}

fn resolve_variable<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: VariableDeclaration<'a>,
) -> Result<VariableDeclaration<'a>, IE<'a>> {
    Ok(VariableDeclaration {
        variable_type: resolve_spanned(gst, Mode::DECL, decl.variable_type)?,
        ..decl
    })
}

fn resolve_variable_assignment<'a>(
    gst: &GlobalSymbolTable<'a>,
    decl: VariableDeclarationAssignment<'a>,
) -> Result<VariableDeclarationAssignment<'a>, IE<'a>> {
    Ok(VariableDeclarationAssignment {
        variable_type: decl
            .variable_type
            .map(|t| resolve_spanned(gst, Mode::DECL, t))
            .transpose()?,
        ..decl
    })
}

pub fn resolve_decl<'a>(gst: &GlobalSymbolTable<'a>, decl: Decl<'a>) -> Result<Decl<'a>, IE<'a>> {
    Ok(match decl {
        Decl::VarDecl(v) => Decl::VarDecl(resolve_variable(gst, v)?),
        Decl::VarDeclAss(v) => Decl::VarDeclAss(resolve_variable_assignment(gst, v)?),
        Decl::FnDecl(f) => Decl::FnDecl(resolve_fn_decl(gst, f)?),
        Decl::NativeDecl(f) => Decl::NativeDecl(resolve_fn_decl(gst, f)?),
        Decl::StructDecl(s) => Decl::StructDecl(resolve_struct(gst, s)?),
        Decl::TypeDecl(t) => Decl::TypeDecl(resolve_alias(gst, t)?),
        Decl::TraitDecl(t) => Decl::TraitDecl(resolve_trait(gst, t)?),
        Decl::EnumDecl(e) => Decl::EnumDecl(resolve_enum(gst, e)?),
        other => other,
    })
}

pub fn resolve_impl<'a>(gst: &GlobalSymbolTable<'a>, ipl: Impl<'a>) -> Result<Impl<'a>, IE<'a>> {
    Ok(match ipl {
        Impl::TraitImpl(til) => Impl::TraitImpl(TraitImpl {
            type_identifier: resolve_spanned(gst, Mode::IMPL_HEAD, til.type_identifier)?,
            skill_generics: resolve_all(gst, Mode::IMPL_HEAD, til.skill_generics)?,
            ..til
        }),
        other => other,
    })
}

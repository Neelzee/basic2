use crate::interpreter::{
    gst::GlobalSymbolTable,
    gstate::{Completion, IE},
    unify::{Bindings, unify},
};
use common::{
    identifier::{Identifier, Reference},
    spanned::Spanned,
    types::{GenericArg, MonoType, PolyType, Type},
};
use parser::{
    common::{B2OpInner, primitive::Primitive, uniop::UniOp},
    pexpr::PExpr,
    pstmt::decls::variants::{FunctionDeclaration, VariableDeclarationAssignment},
};

pub fn nil<'a>() -> Completion<'a> {
    Completion::Normal(Spanned::empty(PExpr::Nil))
}

pub fn spanned_type<'a>(gst: &GlobalSymbolTable<'a>, e: &Spanned<PExpr<'a>>) -> Spanned<Type<'a>> {
    Spanned {
        span: e.span.clone(),
        node: infer_type(gst, e),
    }
}

fn call_result_type<'a>(
    gst: &GlobalSymbolTable<'a>,
    name: &'a str,
    arguments: &[Spanned<PExpr<'a>>],
) -> Type<'a> {
    let argument_types: Vec<Type<'a>> = arguments.iter().map(|x| infer_type(gst, x)).collect();
    if let Some(decl) = gst.lookup_fn_decl(name) {
        return match &decl.return_type {
            Some(ret) => bind_generics(&ret.node, decl, &argument_types),
            None => Type::nil(),
        };
    }
    match gst.lookup_skill_of_method(name) {
        Some(skill) => op_result_type(
            gst,
            skill,
            name,
            argument_types.first().cloned().unwrap_or_else(Type::nil),
        ),
        None => Type::nil(),
    }
}

fn bind_generics<'a>(
    ret: &Type<'a>,
    decl: &FunctionDeclaration<'a>,
    argument_types: &[Type<'a>],
) -> Type<'a> {
    let Type::Mono(MonoType::Generic(var)) = ret else {
        return ret.clone();
    };
    if !decl.generics.iter().any(|(g, _)| g.node == var.node) {
        return ret.clone();
    }
    decl.parameters
        .iter()
        .zip(argument_types)
        .find(|(param, _)| param.node == *ret)
        .map(|(_, arg)| arg.clone())
        .unwrap_or_else(|| ret.clone())
}

fn op_result_type<'a>(
    gst: &GlobalSymbolTable<'a>,
    skill: Identifier<'a>,
    method: &str,
    operand: Type<'a>,
) -> Type<'a> {
    gst.lookup_trait_decl(skill)
        .and_then(|d| d.decls.iter().find(|(name, ..)| name.node == method))
        .map(|(_, _, _, ret)| match ret {
            Some(t) => subst_self(&t.node, &operand),
            None => Type::nil(),
        })
        .unwrap_or(operand)
}

pub fn subst_self<'a>(t: &Type<'a>, with: &Type<'a>) -> Type<'a> {
    let sub = |x: &Spanned<Type<'a>>| Spanned::new(x.span.clone(), subst_self(&x.node, with));
    match t {
        Type::Mono(MonoType::SelfType) => with.clone(),
        Type::Mono(_) => t.clone(),
        Type::Poly(PolyType::Tuple { fst, snd }) => Type::tuple(sub(fst), sub(snd)),
        Type::Poly(PolyType::List(x)) => Type::list(sub(x)),
        Type::Poly(PolyType::FnType { input, output }) => Type::fun(sub(input), sub(output)),
    }
}

pub fn dispatch_type<'a>(gst: &GlobalSymbolTable<'a>, value: &PExpr<'a>) -> Type<'a> {
    match infer_type(gst, value) {
        Type::Mono(MonoType::EnumVariant(ident, _)) => Type::enum_type(ident.identifier()),
        other => other.dispatch_key(),
    }
}

pub fn infer_type<'a>(gst: &GlobalSymbolTable<'a>, value: &PExpr<'a>) -> Type<'a> {
    match value {
        PExpr::Nil => Type::nil(),
        PExpr::Literal(primitive) => match primitive {
            Primitive::Int(_) => Type::int(),
            Primitive::Float(_) => Type::float(),
            Primitive::Str(_) => Type::str(),
            Primitive::Bool(_) => Type::bool(),
        },
        PExpr::Tuple(fst, snd) => Type::tuple(spanned_type(gst, fst), spanned_type(gst, snd)),
        PExpr::List(xs) => Type::list(
            xs.first()
                .map(|x| spanned_type(gst, x))
                .unwrap_or_else(|| Spanned::empty(Type::wildcard())),
        ),
        PExpr::Variable(var) => match gst.lookup_var(*var) {
            Some(var) => var
                .variable_type
                .as_ref()
                .map(|t| t.node.clone())
                .unwrap_or_else(|| infer_type(gst, &var.value)),
            None => Type::nil(),
        },
        PExpr::Group(inner) => infer_type(gst, inner),
        PExpr::FunctionCall { ident, arguments } => call_result_type(gst, ident.node, arguments),
        PExpr::MethodCall {
            ident,
            arguments,
            receiver,
            ..
        } => {
            let all: Vec<_> = std::iter::once(receiver.as_ref().clone())
                .chain(arguments.iter().cloned())
                .collect();
            call_result_type(gst, ident.node, &all)
        }
        PExpr::Op(b2_op) => {
            // The operand the skill dispatches on: the left side of a binary
            // operation, the only operand otherwise.
            let operand = match b2_op.inner() {
                B2OpInner::Prefix(_, x) | B2OpInner::Postfix(x, _) => x,
                B2OpInner::Binary(l, _, _) => l,
            };
            let (skill, method) = b2_op.skill();
            op_result_type(
                gst,
                Identifier::local(skill),
                method,
                infer_type(gst, operand),
            )
        }
        PExpr::Struct { ident, .. } => {
            Type::r#struct(Spanned::new(ident.span.clone(), gst.type_name(ident.node)))
        }
        PExpr::StructFieldAccessing { ident, field } => gst
            .lookup_struct_decl(ident.node)
            .and_then(|d| d.fields.get(field))
            .map(|t| t.node.clone())
            .unwrap_or_default(),
        PExpr::Enum {
            ident, instance, ..
        } => Type::r#enum(
            Spanned::new(
                ident.span.clone(),
                Reference::Resolved(gst.type_name(ident.node)),
            ),
            instance.clone(),
        ),
    }
}

fn applied_type<'a>(gst: &GlobalSymbolTable<'a>, e: &Spanned<PExpr<'a>>) -> Spanned<Type<'a>> {
    Spanned {
        span: e.span.clone(),
        node: infer_applied_type(gst, &e.node),
    }
}

fn generalize<'a>(ty: Type<'a>) -> Type<'a> {
    let spanned = |t: Box<Spanned<Type<'a>>>| {
        let Spanned { span, node } = *t;
        Box::new(Spanned::new(span, generalize(node)))
    };
    match ty {
        Type::Mono(MonoType::EnumVariant(ident, _)) => Type::enum_type(ident.identifier()),
        Type::Poly(PolyType::List(inner)) => Type::Poly(PolyType::List(spanned(inner))),
        Type::Poly(PolyType::Tuple { fst, snd }) => Type::Poly(PolyType::Tuple {
            fst: spanned(fst),
            snd: spanned(snd),
        }),
        other => other,
    }
}

fn applied_enum_type<'a>(
    gst: &GlobalSymbolTable<'a>,
    ident: &Spanned<Reference<'a>>,
    instance: &Spanned<&'a str>,
    values: &[Spanned<PExpr<'a>>],
) -> Type<'a> {
    let name = Spanned::new(
        ident.span.clone(),
        Reference::Resolved(gst.type_name(ident.node)),
    );
    let Some(decl) = gst.lookup_enum_decl(ident.node) else {
        return Type::r#enum(name, instance.clone());
    };
    if decl.generics.is_empty() {
        return Type::r#enum(name, instance.clone());
    }
    let payloads = decl
        .enumerations
        .iter()
        .find(|(name, _)| name.node == instance.node)
        .map(|(_, payloads)| payloads.as_slice())
        .unwrap_or_default();
    let mut bindings = Bindings::new();
    for (payload, value) in payloads.iter().zip(values) {
        let _ = unify(
            gst,
            &decl.generics,
            &payload.node,
            &infer_applied_type(gst, &value.node),
            &mut bindings,
        );
    }
    let generics = decl
        .generics
        .iter()
        .map(|(name, _)| {
            let bound = bindings
                .get(name.node)
                .cloned()
                .unwrap_or_else(Type::wildcard);
            GenericArg::new(Spanned::new(name.span.clone(), generalize(bound)), None)
        })
        .collect();
    Type::Mono(MonoType::TypeVarGen {
        ident: name,
        generics,
    })
}

pub fn infer_applied_type<'a>(gst: &GlobalSymbolTable<'a>, value: &PExpr<'a>) -> Type<'a> {
    match value {
        PExpr::Tuple(fst, snd) => Type::tuple(applied_type(gst, fst), applied_type(gst, snd)),
        PExpr::List(xs) => Type::list(
            xs.first()
                .map(|x| applied_type(gst, x))
                .unwrap_or_else(|| Spanned::empty(Type::wildcard())),
        ),
        PExpr::Group(inner) => infer_applied_type(gst, inner),
        PExpr::Variable(var) => match gst.lookup_var(*var) {
            Some(var) => var
                .variable_type
                .as_ref()
                .map(|t| t.node.clone())
                .unwrap_or_else(|| infer_applied_type(gst, &var.value)),
            None => Type::nil(),
        },
        PExpr::Enum {
            ident,
            instance,
            values,
        } => applied_enum_type(gst, ident, instance, values),
        other => infer_type(gst, other),
    }
}

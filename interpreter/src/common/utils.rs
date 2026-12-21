use crate::interpreter::{
    gst::GlobalSymbolTable,
    gstate::{Completion, IE},
};
use common::{
    spanned::Spanned,
    types::{MonoType, PolyType, Type},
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
    let Type::Mono(MonoType::TypeVar(var)) = ret else {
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
    skill: &'a str,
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

fn subst_self<'a>(t: &Type<'a>, with: &Type<'a>) -> Type<'a> {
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
        Type::Mono(MonoType::EnumVariant(ident, _)) => Type::Mono(MonoType::TypeVar(ident)),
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
        PExpr::List(xs) => Type::list(xs.first().map(|x| spanned_type(gst, x)).unwrap_or_default()),
        PExpr::Variable(var) => match gst.lookup_var(var) {
            Some(var) => var
                .variable_type
                .as_ref()
                .map(|t| t.node.clone())
                .unwrap_or_else(|| infer_type(gst, &var.value)),
            None => Type::nil(),
        },
        PExpr::Group(inner) => infer_type(gst, inner),
        PExpr::FunctionCall { ident, arguments } => call_result_type(gst, ident.node, arguments),
        PExpr::Op(b2_op) => {
            // The operand the skill dispatches on: the left side of a binary
            // operation, the only operand otherwise.
            let operand = match b2_op.inner() {
                B2OpInner::Prefix(_, x) | B2OpInner::Postfix(x, _) => x,
                B2OpInner::Binary(l, _, _) => l,
            };
            let (skill, method) = b2_op.skill();
            op_result_type(gst, skill, method, infer_type(gst, operand))
        }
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

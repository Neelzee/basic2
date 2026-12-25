use crate::{
    ToB2,
    consts::{
        pstms::{
            ENUM_INDEXING_KW,
            fns::{
                FUNCTION_GENERICS_DELIMITER_KW, FUNCTION_GENERICS_END_KW,
                FUNCTION_GENERICS_START_KW, FUNCTION_TYPE_ARROW_KW, FUNCTION_TYPE_END_KW,
                FUNCTION_TYPE_START_KW,
            },
        },
        types::{
            BOOL_TYPE_KW, FLOAT_TYPE_KW, INT_TYPE_KW, LIST_END_KW, LIST_START_KW, NIL_TYPE_KW,
            SELF_TYPE_KW, STR_TYPE_KW, TUPLE_DELIMITER_KW, TUPLE_END_KW, TUPLE_START_KW,
        },
    },
    identifier::{Identifier, Reference},
    spanned::Spanned,
    types::{MonoType, PolyType, Type},
};

impl<'a> Type<'a> {
    pub const fn sentinel() -> Self {
        Self::Mono(MonoType::SentinelType)
    }

    pub const fn wildcard() -> Self {
        Self::Mono(MonoType::Wildcard)
    }

    pub const fn nil() -> Self {
        Self::Mono(MonoType::Nil)
    }

    pub const fn int() -> Self {
        Self::Mono(MonoType::Int)
    }

    pub const fn float() -> Self {
        Self::Mono(MonoType::Float)
    }

    pub const fn str() -> Self {
        Self::Mono(MonoType::Str)
    }

    pub const fn bool() -> Self {
        Self::Mono(MonoType::Bool)
    }

    pub fn tuple(fst: Spanned<Self>, snd: Spanned<Self>) -> Self {
        Self::Poly(PolyType::Tuple {
            fst: Box::new(fst),
            snd: Box::new(snd),
        })
    }

    pub fn list(elem: Spanned<Self>) -> Self {
        Self::Poly(PolyType::List(Box::new(elem)))
    }

    pub fn dispatch_key(self) -> Self {
        match self {
            Self::Poly(PolyType::List(_)) => Self::list(Spanned::empty(Self::sentinel())),
            Self::Poly(PolyType::Tuple { .. }) => Self::Poly(PolyType::Tuple {
                fst: Box::new(Spanned::empty(Self::sentinel())),
                snd: Box::new(Spanned::empty(Self::sentinel())),
            }),
            other => other,
        }
    }

    pub fn fun(input: Spanned<Self>, output: Spanned<Self>) -> Self {
        Self::Poly(PolyType::FnType {
            input: Box::new(input),
            output: Box::new(output),
        })
    }

    pub fn r#enum(identifier: Spanned<Reference<'a>>, instance: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::EnumVariant(identifier, instance))
    }

    pub fn var(identifier: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::TypeVar(identifier))
    }

    pub fn r#struct(identifier: Spanned<Identifier<'a>>) -> Self {
        Self::Mono(MonoType::StructType(identifier))
    }

    pub fn generic(identifier: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::Generic(identifier))
    }

    pub fn enum_type(identifier: Spanned<Identifier<'a>>) -> Self {
        Self::Mono(MonoType::EnumType(identifier))
    }

    pub fn bind_generics(self, generics: &[&str]) -> Self {
        match self {
            Self::Mono(MonoType::TypeVar(id)) if generics.contains(&id.node) => {
                Self::Mono(MonoType::Generic(id))
            }
            Self::Mono(MonoType::TypeVarGen {
                ident,
                generics: args,
            }) => Self::Mono(MonoType::TypeVarGen {
                ident,
                generics: args
                    .into_iter()
                    .map(|arg| arg.map_type(|ty| ty.bind_generics(generics)))
                    .collect(),
            }),
            Self::Poly(poly) => Self::Poly(match poly {
                PolyType::List(inner) => PolyType::List(bind_boxed(inner, generics)),
                PolyType::Tuple { fst, snd } => PolyType::Tuple {
                    fst: bind_boxed(fst, generics),
                    snd: bind_boxed(snd, generics),
                },
                PolyType::FnType { input, output } => PolyType::FnType {
                    input: bind_boxed(input, generics),
                    output: bind_boxed(output, generics),
                },
            }),
            other => other,
        }
    }
}

fn bind_boxed<'a>(t: Box<Spanned<Type<'a>>>, generics: &[&str]) -> Box<Spanned<Type<'a>>> {
    let Spanned { span, node } = *t;
    Box::new(Spanned {
        span,
        node: node.bind_generics(generics),
    })
}

impl<'a> Spanned<Type<'a>> {
    pub fn bind_generics(self, generics: &[&str]) -> Self {
        let Spanned { span, node } = self;
        Spanned {
            span,
            node: node.bind_generics(generics),
        }
    }
}

impl<'a> ToB2 for Type<'a> {
    fn to_b2(&self) -> String {
        match self {
            Self::Mono(m) => m.to_b2(),
            Self::Poly(p) => p.to_b2(),
        }
    }
}

impl<'a> Default for Type<'a> {
    fn default() -> Self {
        Self::Mono(MonoType::default())
    }
}

impl<'a> From<Spanned<&'a str>> for Type<'a> {
    fn from(value: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::TypeVar(value))
    }
}

impl<'a> ToB2 for MonoType<'a> {
    fn to_b2(&self) -> String {
        match self {
            MonoType::Nil => NIL_TYPE_KW.to_string(),
            MonoType::Str => STR_TYPE_KW.to_string(),
            MonoType::Int => INT_TYPE_KW.to_string(),
            MonoType::Float => FLOAT_TYPE_KW.to_string(),
            MonoType::Bool => BOOL_TYPE_KW.to_string(),
            MonoType::SelfType => SELF_TYPE_KW.to_string(),
            MonoType::TypeVar(v) | MonoType::Generic(v) => v.to_string(),
            MonoType::EnumType(v) => v.to_string(),
            MonoType::TypeVarGen { ident, generics } => format!(
                "{ident}{FUNCTION_GENERICS_START_KW}{}{FUNCTION_GENERICS_END_KW}",
                generics
                    .iter()
                    .map(|arg| match &arg.bound {
                        Some(bound) => format!("{} KNOWS {bound}", arg.ty.node.to_b2()),
                        None => arg.ty.node.to_b2(),
                    })
                    .collect::<Vec<_>>()
                    .join(FUNCTION_GENERICS_DELIMITER_KW)
            ),
            MonoType::EnumVariant(id, var) => format!("{id}{ENUM_INDEXING_KW}{var}"),
            MonoType::StructType(ident) => ident.to_string(),
            MonoType::SentinelType | MonoType::Wildcard => "_".to_string(),
        }
    }
}

impl<'a, T: ToB2> ToB2 for PolyType<T> {
    fn to_b2(&self) -> String {
        match self {
            PolyType::Tuple { fst, snd } => format!(
                "{TUPLE_START_KW}{}{TUPLE_DELIMITER_KW}{}{TUPLE_END_KW}",
                fst.node.to_b2(),
                snd.node.to_b2()
            ),
            PolyType::List(t) => format!("{LIST_START_KW}{}{LIST_END_KW}", t.node.to_b2()),
            PolyType::FnType { input, output } => format!(
                "{FUNCTION_TYPE_START_KW}{}{FUNCTION_TYPE_ARROW_KW}{}{FUNCTION_TYPE_END_KW}",
                input.node.to_b2(),
                output.node.to_b2()
            ),
        }
    }
}

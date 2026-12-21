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
    spanned::Spanned,
    types::{MonoType, PolyType, Type},
};

impl<'a> Type<'a> {
    pub const fn sentinel() -> Self {
        Self::Mono(MonoType::SentinelType)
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

    pub fn r#enum(identifier: Spanned<&'a str>, instance: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::EnumVariant(identifier, instance))
    }

    pub fn var(identifier: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::TypeVar(identifier))
    }

    pub fn r#struct(identifier: Spanned<&'a str>) -> Self {
        Self::Mono(MonoType::StructType(identifier))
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
            MonoType::TypeVar(v) => v.to_string(),
            MonoType::TypeVarGen { ident, generics } => format!(
                "{ident}{FUNCTION_GENERICS_START_KW}{}{FUNCTION_GENERICS_END_KW}",
                generics
                    .into_iter()
                    .map(|(s, r)| if let Some(r) = r {
                        format!("{s} KNOWS {r}")
                    } else {
                        s.node.to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(FUNCTION_GENERICS_DELIMITER_KW)
            ),
            MonoType::EnumVariant(id, var) => format!("{id}{ENUM_INDEXING_KW}{var}"),
            MonoType::StructType(ident) => ident.to_string(),
            MonoType::SentinelType => unreachable!("Sentinel type"),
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

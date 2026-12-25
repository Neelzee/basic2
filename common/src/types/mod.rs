use crate::{
    identifier::{Identifier, Reference},
    spanned::Spanned,
};

mod impls;
mod parser;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type<'a> {
    Mono(MonoType<'a>),
    Poly(PolyType<Self>),
}

#[derive(Debug, Clone, PartialEq, Default, Eq, Hash)]
pub enum MonoType<'a> {
    #[default]
    Nil,
    Str,
    Int,
    Float,
    Bool,
    SelfType,
    /// Can be a Type alias, a generic, and a struct
    TypeVar(Spanned<&'a str>),
    Generic(Spanned<&'a str>),
    EnumType(Spanned<Identifier<'a>>),
    TypeVarGen {
        ident: Spanned<Reference<'a>>,
        generics: Vec<GenericArg<'a>>,
    },
    /// # Example
    ///
    /// ```b2
    /// ENUMS Num
    ///   One;
    ///   Two;
    /// END
    ///
    /// DECL ConstOne() : Num.One;
    /// IMPL ConstOne()
    ///   RETURN Num.One;
    /// ```
    EnumVariant(Spanned<Reference<'a>>, Spanned<&'a str>),
    StructType(Spanned<Identifier<'a>>),
    SentinelType,
    Wildcard,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GenericArg<'a> {
    pub ty: Spanned<Type<'a>>,
    pub bound: Option<Spanned<&'a str>>,
}

impl<'a> GenericArg<'a> {
    pub fn new(ty: Spanned<Type<'a>>, bound: Option<Spanned<&'a str>>) -> Self {
        Self { ty, bound }
    }

    pub fn map_type(self, f: impl FnOnce(Type<'a>) -> Type<'a>) -> Self {
        let Spanned { span, node } = self.ty;
        Self {
            ty: Spanned::new(span, f(node)),
            bound: self.bound,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PolyType<T> {
    Tuple {
        fst: Box<Spanned<T>>,
        snd: Box<Spanned<T>>,
    },
    List(Box<Spanned<T>>),
    FnType {
        input: Box<Spanned<T>>,
        output: Box<Spanned<T>>,
    },
}

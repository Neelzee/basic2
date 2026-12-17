use crate::spanned::Spanned;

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
    TypeVarGen {
        ident: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>,  Option<Spanned<&'a str>>)>,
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
    EnumVariant(Spanned<&'a str>, Spanned<&'a str>),
    StructType(Spanned<&'a str>),
    SentinelType,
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

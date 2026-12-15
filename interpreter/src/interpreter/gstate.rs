use crate::interpreter::{gst::GlobalSymbolTable, nil};
use common::{spanned::Spanned, types::Type};
use parser::{pexpr::PExpr, pstmt::when_match::WhenMatch};

#[derive(Debug, Clone)]
pub enum IE<'a> {
    WhenErrorExpectedTypeGotList {
        r#match: WhenMatch<'a>,
        list: Vec<Spanned<PExpr<'a>>>,
        r#type: Type<'a>,
    },
    WhenErrorExpectedStructGotList {
        r#match: WhenMatch<'a>,
        list: Vec<Spanned<PExpr<'a>>>,
    },
    ExpectedBoolGot(Spanned<PExpr<'a>>),
    UnpackingNonUnpackableType(Type<'a>),
    IndexingErrorOutOfBounds {
        index: isize,
        bounds: usize,
    },
    IndexingErrorInvalidIndexee {
        indexee: Spanned<PExpr<'a>>,
    },
    IndexingErrorInvalidType {
        index: Spanned<PExpr<'a>>,
        indexee: Spanned<PExpr<'a>>,
    },
    UnpackingCountMissmatch {
        ident_count: usize,
        expr_count: usize,
    },
    FnErrMissingArgument(Spanned<&'a str>, usize, Spanned<&'a str>),
    UndefinedVariable(Spanned<&'a str>),
    FnErrMissingImplementation(Spanned<&'a str>),
    FnErrMissingDeclaration(Spanned<&'a str>),
    FnErrArgumentMissMatch(Spanned<&'a str>, usize, usize),
    FnErrArgumentParity {
        expected: usize,
        got: usize,
    },
    StructAccessingOnNonStruct(Spanned<&'a str>, Spanned<&'a str>, Type<'a>),
    StructAccessingOnNonExistingField {
        ident: Spanned<&'a str>,
        field: Spanned<&'a str>,
    },
    StructAccessingOnNonExistingStruct {
        ident: Spanned<&'a str>,
        field: Spanned<&'a str>,
    },
    TraitErrMissingDeclaration {
        r#type: Spanned<Type<'a>>,
        skill: Spanned<&'a str>,
    },
    MoreArgumentsSuppliedToFunctionThanExpected(
        Spanned<&'a str>,
        Vec<Spanned<PExpr<'a>>>,
        Vec<(Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)>,
    ),
    // NOTE: Needed?
    MissingVariableDeclaration(Spanned<&'a str>),
    BreakOutsideLoop,
    ContinueOutsideLoop,
}

pub enum IR<'a, T> {
    Ok { gst: GlobalSymbolTable<'a>, val: T },
    Err(IE<'a>),
}

#[derive(Debug, Clone)]
pub enum Completion<'a> {
    Normal(Spanned<PExpr<'a>>),
    Break,
    Continue,
    Return(Spanned<PExpr<'a>>),
}

impl<'a> Completion<'a> {
    pub fn is_normal(&self) -> bool {
        match self {
            Completion::Normal(_) => true,
            _ => false,
        }
    }

    pub fn inner_or_nil(self) -> Spanned<PExpr<'a>> {
        match self {
            Completion::Normal(spanned) | Completion::Return(spanned) => spanned,
            _ => Spanned::empty(PExpr::Nil),
        }
    }
}

impl<'a, T> IR<'a, T> {
    pub fn map<F, K>(self, f: F) -> IR<'a, K>
    where
        F: Fn(T) -> K,
    {
        match self {
            Self::Ok { gst, val } => IR::Ok { val: f(val), gst },
            Self::Err(err) => IR::Err(err),
        }
    }

    pub fn scope<F, K>(self, f: F) -> IR<'a, K>
    where
        F: FnOnce((GlobalSymbolTable<'a>, T)) -> IR<'a, K>,
    {
        match self {
            IR::Ok { gst, val } => f((gst.scope(), val)).reduce_scope(),
            IR::Err(ie) => IR::Err(ie),
        }
    }

    pub fn and_then<F, K>(self, f: F) -> IR<'a, K>
    where
        F: FnOnce((GlobalSymbolTable<'a>, T)) -> IR<'a, K>,
    {
        match self {
            Self::Ok { gst, val } => f((gst, val)),
            Self::Err(err) => IR::Err(err),
        }
    }

    fn reduce_scope(self) -> Self {
        match self {
            Self::Ok { gst, val } => Self::Ok {
                gst: gst.drop_scope(),
                val,
            },
            err @ Self::Err(_) => err,
        }
    }

    pub fn unwrap_or(self, fallback: T) -> T {
        match self {
            IR::Ok { val, .. } => val,
            IR::Err(_) => fallback,
        }
    }
}

impl<'a, T> From<Result<IR<'a, T>, IE<'a>>> for IR<'a, T> {
    fn from(value: Result<IR<'a, T>, IE<'a>>) -> Self {
        match value {
            Ok(val) => val,
            Err(err) => Self::Err(err),
        }
    }
}

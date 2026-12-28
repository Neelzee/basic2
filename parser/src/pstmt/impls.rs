use common::{spanned::Spanned, types::Type};

use crate::{pexpr::PExpr, pstmt::PStmt};

#[derive(Debug, PartialEq, Clone)]
pub enum Impl<'a> {
    FnImpl(FunctionImplementation<'a>),
    TraitImpl(TraitImpl<'a>),
}

#[derive(Debug, PartialEq, Clone)]
pub struct FunctionImplementation<'a> {
    pub identifier: Spanned<&'a str>,
    pub parameters: Vec<(Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)>,
    pub body: Vec<PStmt<'a>>,
    pub module: Option<&'a str>,
    pub scope: usize,
}

impl<'a> FunctionImplementation<'a> {
    pub fn is_native(&self) -> bool {
        matches!(self.body.as_slice(), [PStmt::ByInstinct])
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct TraitImpl<'a> {
    pub type_identifier: Spanned<Type<'a>>,
    pub head_bounds: Vec<Option<Spanned<&'a str>>>,
    pub skill_identifier: Spanned<&'a str>,
    pub skill_generics: Vec<Spanned<Type<'a>>>,
    pub body: Vec<PStmt<'a>>,
}

impl<'a> Impl<'a> {
    pub fn as_fn_impl(self) -> Option<FunctionImplementation<'a>> {
        match self {
            Impl::FnImpl(fun) => Some(fun),
            _ => None,
        }
    }

    pub fn as_trait_impl(self) -> Option<TraitImpl<'a>> {
        match self {
            Impl::TraitImpl(trt) => Some(trt),
            _ => None,
        }
    }

    pub fn new_fn(
        identifier: Spanned<&'a str>,
        parameters: Vec<(Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)>,
        body: Vec<PStmt<'a>>,
    ) -> Self {
        Self::FnImpl(FunctionImplementation {
            identifier,
            parameters,
            body,
            module: None,
            scope: 0,
        })
    }

    pub fn new_trait(
        type_identifier: Spanned<Type<'a>>,
        head_bounds: Vec<Option<Spanned<&'a str>>>,
        skill_identifier: Spanned<&'a str>,
        skill_generics: Vec<Spanned<Type<'a>>>,
        body: Vec<PStmt<'a>>,
    ) -> Self {
        Self::TraitImpl(TraitImpl {
            head_bounds,
            skill_identifier,
            skill_generics,
            type_identifier,
            body,
        })
    }
}

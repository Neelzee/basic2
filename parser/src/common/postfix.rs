use crate::{
    common::ToB2,
    pexpr::PExpr,
    utils::{B2PResult, Input},
};
use common::consts::{
    ops::{DECR_KW, INCR_KW},
    skills::{
        DECR_METHOD_SKILL_KW, DECR_SKILL_KW, INCR_METHOD_SKILL_KW, INCR_SKILL_KW,
        INDEX_METHOD_SKILL_KW, INDEX_SKILL_KW,
    },
    types::{LIST_END_KW, LIST_START_KW},
};
use nom::{
    Parser, branch::alt, bytes::complete::tag, character::complete::multispace0, error::context,
    sequence::delimited,
};

#[derive(Debug, PartialEq, Clone)]
pub enum Postfix<'a> {
    Incr,
    Decr,
    Index(PExpr<'a>),
}

impl<'a> Postfix<'a> {
    pub fn parse_postfix(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "post-fix",
            alt((
                tag(INCR_KW).map(|_| Self::Incr),
                tag(DECR_KW).map(|_| Self::Decr),
                Self::parse_index,
            )),
        )
        .parse(input)
    }

    pub fn parse_index(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "post-fix-index",
            delimited(
                tag(LIST_START_KW).and(multispace0),
                PExpr::parse_expr,
                multispace0.and(tag(LIST_END_KW)),
            ),
        )
        .map(|expr| Self::Index(expr))
        .parse(input)
    }

    pub fn skill(&self) -> (&'static str, &'static str) {
        match self {
            Postfix::Incr => (INCR_SKILL_KW, INCR_METHOD_SKILL_KW),
            Postfix::Decr => (DECR_SKILL_KW, DECR_METHOD_SKILL_KW),
            Postfix::Index(_) => (INDEX_SKILL_KW, INDEX_METHOD_SKILL_KW),
        }
    }
}

impl<'a> ToB2 for Postfix<'a> {
    fn to_b2(&self) -> String {
        match self {
            Postfix::Incr => INCR_KW.to_string(),
            Postfix::Decr => DECR_KW.to_string(),
            Postfix::Index(lex_expr) => {
                format!("{}{}{}", LIST_START_KW, lex_expr.to_b2(), LIST_END_KW)
            }
        }
    }
}

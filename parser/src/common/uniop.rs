use crate::{
    common::ToB2,
    utils::{B2PResult, Input},
};
use common::consts::{
    ops::NEGATION_KW,
    skills::{NEGATION_METHOD_SKILL_KW, NEGATION_SKILL_KW},
};
use nom::{Parser, bytes::complete::tag};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UniOp {
    /// Expression that starts with !
    Neg,
}

impl UniOp {
    pub fn parse_unary_operation_symbol(input: Input) -> B2PResult<Self> {
        tag(NEGATION_KW).map(|_| Self::Neg).parse(input)
    }

    pub fn skill(&self) -> (&'static str, &'static str) {
        match self {
            UniOp::Neg => (NEGATION_SKILL_KW, NEGATION_METHOD_SKILL_KW),
        }
    }
}

impl ToB2 for UniOp {
    fn to_b2(&self) -> String {
        match self {
            UniOp::Neg => NEGATION_KW.to_string(),
        }
    }
}

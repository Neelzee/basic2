use crate::{
    pstmt::PStmt,
    utils::{
        B2PResult, Input,
        helper_parsers::{parse_identifier, parse_statements},
    },
};
use common::consts::pstms::{BEGIN_MODULE_KW, END_MODULE_KW, MODULE_KW, ONE_SPACE_KW};
use nom::{
    Parser,
    bytes::complete::tag,
    character::complete::multispace0,
    combinator::verify,
    error::context,
    sequence::{delimited, preceded},
};

#[derive(Debug)]
pub struct PModule<'a> {
    start_identifier: String,
    end_identifier: String,
    statements: Vec<PStmt<'a>>,
}

impl<'a> PModule<'a> {
    pub fn idents(&self) -> (&str, &str) {
        (&self.start_identifier, &self.end_identifier)
    }

    pub fn get_statements(&self) -> &[PStmt<'a>] {
        &self.statements
    }

    pub fn statements(self) -> Vec<PStmt<'a>> {
        self.statements
    }

    pub fn parse_program(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "module",
            verify(
                (
                    context(
                        "module-start-identifier",
                        preceded(
                            (
                                tag(BEGIN_MODULE_KW),
                                tag(ONE_SPACE_KW),
                                tag(MODULE_KW),
                                tag(ONE_SPACE_KW),
                            ),
                            parse_identifier,
                        )
                        .map(|s| s.to_string()),
                    ),
                    context("module-statements", parse_statements),
                    context(
                        "module-end-identifier",
                        preceded(
                            multispace0,
                            delimited(
                                (tag(MODULE_KW), tag(ONE_SPACE_KW)),
                                parse_identifier,
                                (tag(ONE_SPACE_KW), tag(END_MODULE_KW)),
                            ),
                        )
                        .map(|s| s.to_string()),
                    ),
                ),
                |(si, _, ei)| si == ei,
            ),
        )
        .map(|(start_identifier, statements, end_identifier)| Self {
            start_identifier,
            end_identifier,
            statements,
        })
        .parse(input)
    }
}

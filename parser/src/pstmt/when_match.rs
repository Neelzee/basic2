use crate::{
    common::primitive::Primitive,
    pexpr::PExpr,
    pstmt::PStmt,
    ptypes::TypeParser,
    utils::{
        B2PResult, Input,
        helper_parsers::{parse_identifier, parse_poly_list_with, parse_statements, spanned},
    },
};
use common::{
    consts::{
        pexprs::LIST_UNPACKING_KW,
        pstms::{
            structs::STRUCT_FIELD_ACCESS_KW,
            when::{
                WHEN_STATEMENT_BRANCH_END_KW, WHEN_STATEMENT_CONDITION_END_KW,
                WHEN_STATEMENT_CONDITION_START_KW, WHEN_STATEMENT_TYPE_START_KW,
            },
        },
        types::{
            LIST_DELIMITER_KW, LIST_END_KW, LIST_START_KW, TUPLE_DELIMITER_KW, TUPLE_END_KW,
            TUPLE_START_KW,
        },
    },
    spanned::Spanned,
    types::Type,
};
use nom::{
    Parser,
    branch::{alt, permutation},
    bytes::complete::tag,
    character::complete::multispace0,
    combinator::opt,
    error::context,
    multi::separated_list0,
    sequence::{delimited, preceded, terminated},
};

#[derive(Debug, PartialEq, Clone)]
pub enum WhenMatch<'a> {
    /// [ ]
    EmptyList {
        condition: Option<Spanned<PExpr<'a>>>,
    },
    /// [x]
    Singleton {
        ident: Spanned<&'a str>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    /// [a, b, ...xs]
    VariadicList {
        idents: Vec<Spanned<&'a str>>,
        remainder: Option<Spanned<&'a str>>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    TupleBranch {
        fst: PExpr<'a>,
        snd: PExpr<'a>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    EnumBranch {
        /// Enum expression
        r#enum: PExpr<'a>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    /// 0, "Q", TRUE
    Literal {
        value: Primitive,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    /// x
    CatchAll {
        ident: Spanned<&'a str>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    /// IS INT
    /// Matches if the value is assignable to the specified type
    Type {
        b2_type: Spanned<Type<'a>>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
    // [::field_a, ::field_b] AND field_a < field_b FOLLOWS ...
    StructField {
        fields: Vec<Spanned<&'a str>>,
        condition: Option<Spanned<PExpr<'a>>>,
    },
}

type WMResult<'a> = B2PResult<'a, (WhenMatch<'a>, Vec<PStmt<'a>>)>;

impl<'a> WhenMatch<'a> {
    pub fn parse(input: Input<'a>) -> WMResult<'a> {
        context(
            "when-match",
            alt((
                Self::parse_empty_list,
                Self::parse_singleton,
                Self::parse_variadic_list,
                Self::parse_literal,
                Self::parse_catch_all,
                Self::parse_type,
                Self::parse_struct,
                Self::parse_tuple,
                Self::parse_enum,
            )),
        )
        .parse(input)
    }

    fn parse_condition_and_stmt(
        input: Input<'a>,
    ) -> B2PResult<'a, (Option<Spanned<PExpr<'a>>>, Vec<PStmt<'a>>)> {
        context(
            "condition-and-statements",
            (
                delimited(
                    opt((
                        multispace0,
                        tag(WHEN_STATEMENT_CONDITION_START_KW),
                        multispace0,
                    )),
                    context(
                        "optional-condition",
                        opt(preceded(multispace0, spanned(PExpr::parse_expr))),
                    ),
                    context(
                        "multispace-follows-multispace",
                        (multispace0, tag(WHEN_STATEMENT_CONDITION_END_KW)),
                    ),
                ),
                parse_statements,
            ),
        )
        .parse(input)
    }

    pub fn parse_empty_list(input: Input<'a>) -> WMResult<'a> {
        context(
            "empty-list-branch",
            delimited(
                (tag(LIST_START_KW), multispace0, tag(LIST_END_KW)),
                Self::parse_condition_and_stmt,
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(condition, stmts)| (Self::EmptyList { condition }, stmts))
        .parse(input)
    }

    pub fn parse_singleton(input: Input<'a>) -> WMResult<'a> {
        context(
            "singleton-branch",
            terminated(
                (
                    delimited(
                        (tag(LIST_START_KW), multispace0),
                        spanned(parse_identifier),
                        (multispace0, tag(LIST_END_KW)),
                    ),
                    Self::parse_condition_and_stmt,
                ),
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(identifier, (condition, stmts))| {
            (
                Self::Singleton {
                    ident: identifier,
                    condition,
                },
                stmts,
            )
        })
        .parse(input)
    }

    pub fn parse_variadic_list(input: Input<'a>) -> WMResult<'a> {
        context(
            "variadic-list-branch",
            terminated(
                (
                    (
                        context(
                            "single-variables",
                            preceded(
                                tag(LIST_START_KW),
                                separated_list0(
                                    permutation((multispace0, tag(LIST_DELIMITER_KW), multispace0)),
                                    context("variadic-variables", spanned(parse_identifier)),
                                ),
                            ),
                        ),
                        context(
                            "optional-variadic-variable",
                            terminated(
                                opt(preceded(
                                    (
                                        multispace0,
                                        tag(LIST_DELIMITER_KW),
                                        multispace0,
                                        tag(LIST_UNPACKING_KW),
                                    ),
                                    spanned(parse_identifier),
                                )),
                                (multispace0, tag(LIST_END_KW)),
                            ),
                        ),
                    ),
                    Self::parse_condition_and_stmt,
                ),
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|((identifiers, remainder), (condition, stmts))| {
            (
                Self::VariadicList {
                    idents: identifiers,
                    remainder,
                    condition,
                },
                stmts,
            )
        })
        .parse(input)
    }

    pub fn parse_literal(input: Input<'a>) -> WMResult<'a> {
        context(
            "literal-branch",
            terminated(
                (
                    preceded(multispace0, Primitive::parse_primitive),
                    Self::parse_condition_and_stmt,
                ),
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(value, (condition, stmts))| (Self::Literal { value, condition }, stmts))
        .parse(input)
    }

    pub fn parse_catch_all(input: Input<'a>) -> WMResult<'a> {
        context(
            "catch-all-branch",
            terminated(
                (
                    preceded(multispace0, spanned(parse_identifier)),
                    Self::parse_condition_and_stmt,
                ),
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(identifier, (condition, stmts))| {
            (
                Self::CatchAll {
                    ident: identifier,
                    condition,
                },
                stmts,
            )
        })
        .parse(input)
    }

    pub fn parse_type(input: Input<'a>) -> WMResult<'a> {
        context(
            "type-branch",
            terminated(
                (
                    preceded(
                        (multispace0, tag(WHEN_STATEMENT_TYPE_START_KW), multispace0),
                        spanned(TypeParser::parse_type),
                    ),
                    Self::parse_condition_and_stmt,
                ),
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(b2_type, (condition, stmts))| (Self::Type { b2_type, condition }, stmts))
        .parse(input)
    }

    pub fn parse_enum(input: Input<'a>) -> WMResult<'a> {
        context(
            "enum-branch",
            terminated(
                preceded(
                    multispace0,
                    (
                        delimited(multispace0, context("enum", PExpr::parse_enum), multispace0),
                        Self::parse_condition_and_stmt,
                    ),
                ),
                preceded(multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(r#enum, (condition, stmts))| (Self::EnumBranch { r#enum, condition }, stmts))
        .parse(input)
    }

    pub fn parse_tuple(input: Input<'a>) -> WMResult<'a> {
        context(
            "tuple-branch",
            terminated(
                preceded(
                    multispace0,
                    (
                        (
                            preceded(
                                (multispace0, tag(TUPLE_START_KW), multispace0),
                                context("fst", PExpr::parse_expr),
                            ),
                            terminated(
                                preceded(
                                    (multispace0, tag(TUPLE_DELIMITER_KW), multispace0),
                                    context("snd", PExpr::parse_expr),
                                ),
                                (
                                    multispace0,
                                    tag(TUPLE_END_KW),
                                    multispace0,
                                ),
                            ),
                        ),
                        Self::parse_condition_and_stmt,
                    ),
                ),
                preceded(multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|((fst, snd), (condition, stmts))| {
            (
                Self::TupleBranch {
                    fst,
                    snd,
                    condition,
                },
                stmts,
            )
        })
        .parse(input)
    }

    pub fn parse_struct(input: Input<'a>) -> WMResult<'a> {
        context(
            "struct-branch",
            terminated(
                (
                    delimited(
                        multispace0,
                        parse_poly_list_with(
                            LIST_START_KW,
                            LIST_DELIMITER_KW,
                            LIST_END_KW,
                            preceded(tag(STRUCT_FIELD_ACCESS_KW), spanned(parse_identifier)),
                        ),
                        (tag(WHEN_STATEMENT_CONDITION_END_KW), multispace0),
                    ),
                    Self::parse_condition_and_stmt,
                ),
                (multispace0, tag(WHEN_STATEMENT_BRANCH_END_KW)),
            ),
        )
        .map(|(fields, (condition, stmts))| (Self::StructField { fields, condition }, stmts))
        .parse(input)
    }
}

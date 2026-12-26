use crate::{
    common::{B2Op, binop::BinOp, postfix::Postfix, primitive::Primitive, uniop::UniOp},
    utils::{
        B2PError, B2PResult, Input,
        helper_parsers::{
            parse_identifier, parse_poly_list_with, parse_qualified_identifier, spanned,
        },
    },
};
use anyhow::Result;
use common::{
    ToB2,
    consts::{
        ops::{
            ADD_KW, AND_KW, DIV_KW, EQ_KW, GEQ_KW, GT_KW, LEQ_KW, LT_KW, MOD_KW, MUL_KW, NEQ_KW,
            OR_KW, POW_KW, SUB_KW,
        },
        pexprs::{
            FUNCTION_CALL_DELIMITER_KW, FUNCTION_CALL_END_KW, FUNCTION_CALL_START_KW, GROUP_END_KW,
            GROUP_START_KW, NIL_VAL_KW,
        },
        pstms::{
            ENUM_INDEXING_KW,
            fns::{
                FUNCTION_PARAMETERS_DELIMITER_KW, FUNCTION_PARAMETERS_END_KW,
                FUNCTION_PARAMETERS_START_KW, FUNCTION_RECEIVER_KW, FUNCTION_RECEIVER_SKILL_KW,
            },
            structs::{
                STRUCT_END_KW, STRUCT_FIELD_ACCESS_KW, STRUCT_FIELD_ASSIGNMENT_KW,
                STRUCT_FIELD_END_KW, STRUCT_FIELD_IMPL_KW, STRUCT_KW, STRUCT_START_KW,
            },
            when::WHEN_STATEMENT_CONDITION_END_KW,
        },
        types::{
            LIST_DELIMITER_KW, LIST_END_KW, LIST_START_KW, TUPLE_DELIMITER_KW, TUPLE_END_KW,
            TUPLE_START_KW,
        },
    },
    identifier::Reference,
    spanned::Spanned,
};
use nom::{
    Parser,
    branch::{alt, permutation},
    bytes::complete::tag,
    character::complete::{multispace0, multispace1, space0},
    combinator::opt,
    error::{ErrorKind, FromExternalError, context},
    multi::{many0, separated_list0},
    sequence::{delimited, pair, preceded, separated_pair, terminated},
};
use nom_language::precedence::{Assoc, binary_op, precedence, unary_op};
use std::collections::HashMap;

#[derive(Debug, PartialEq, Clone, Default)]
pub enum PExpr<'a> {
    #[default]
    Nil,
    Literal(Primitive),
    Tuple(Box<Spanned<Self>>, Box<Spanned<Self>>),
    List(Vec<Spanned<Self>>),
    Variable(&'a str),
    Group(Box<Spanned<Self>>),
    FunctionCall {
        ident: Spanned<&'a str>,
        arguments: Vec<Spanned<Self>>,
    },
    MethodCall {
        ident: Spanned<&'a str>,
        arguments: Vec<Spanned<Self>>,
        receiver: Box<Spanned<Self>>,
        skill: Option<Spanned<&'a str>>,
    },
    Op(Box<B2Op<'a>>),
    Struct {
        ident: Spanned<Reference<'a>>,
        field_implementations: HashMap<Spanned<&'a str>, Spanned<Self>>,
    },
    StructFieldAccessing {
        ident: Spanned<&'a str>,
        field: Spanned<&'a str>,
    },
    Enum {
        ident: Spanned<Reference<'a>>,
        instance: Spanned<&'a str>,
        values: Vec<Spanned<Self>>,
    },
}

impl<'a> PExpr<'a> {
    pub fn parse_expr(input: Input<'a>) -> B2PResult<'a, Self> {
        alt((
            Self::parse_precedence,
            Self::parse_enum,
            Self::parse_literal,
            Self::parse_method_call,
            Self::parse_function_call,
            Self::parse_group,
            Self::parse_tuple,
            Self::parse_list,
            Self::parse_struct,
            Self::parse_variable,
        ))
        .parse(input)
    }

    pub fn parse_precedence(i: Input<'a>) -> B2PResult<'a, Self> {
        let expr_parser = alt((
            PExpr::parse_struct_field_accessing,
            PExpr::parse_enum,
            PExpr::parse_method_call,
            PExpr::parse_function_call,
            PExpr::parse_literal,
            PExpr::parse_group,
            PExpr::parse_tuple,
            PExpr::parse_list,
            PExpr::parse_struct,
            PExpr::parse_variable,
        ));

        context(
            "precedence",
            precedence(
                preceded(
                    multispace0,
                    unary_op(1, UniOp::parse_unary_operation_symbol),
                ),
                preceded(multispace0, unary_op(1, Postfix::parse_postfix)),
                preceded(
                    multispace0,
                    alt((
                        binary_op(3, Assoc::Left, tag(ADD_KW).map(|_| BinOp::Add)),
                        binary_op(2, Assoc::Left, tag(MUL_KW).map(|_| BinOp::Mul)),
                        binary_op(3, Assoc::Left, tag(SUB_KW).map(|_| BinOp::Sub)),
                        binary_op(2, Assoc::Left, tag(DIV_KW).map(|_| BinOp::Div)),
                        binary_op(1, Assoc::Left, tag(POW_KW).map(|_| BinOp::Pow)),
                        binary_op(4, Assoc::Left, tag(EQ_KW).map(|_| BinOp::Eq)),
                        binary_op(4, Assoc::Left, tag(GEQ_KW).map(|_| BinOp::Geq)),
                        binary_op(4, Assoc::Left, tag(LEQ_KW).map(|_| BinOp::Leq)),
                        binary_op(4, Assoc::Left, tag(GT_KW).map(|_| BinOp::Gt)),
                        binary_op(4, Assoc::Left, tag(LT_KW).map(|_| BinOp::Lt)),
                        binary_op(4, Assoc::Left, tag(NEQ_KW).map(|_| BinOp::Neq)),
                        binary_op(3, Assoc::Left, tag(MOD_KW).map(|_| BinOp::Mod)),
                        binary_op(5, Assoc::Left, tag(AND_KW).map(|_| BinOp::And)),
                        binary_op(5, Assoc::Left, tag(OR_KW).map(|_| BinOp::Or)),
                    )),
                ),
                preceded(multispace0, expr_parser),
                |op| -> Result<Self> { Ok(Self::Op(Box::new(op.into()))) },
            ),
        )
        .parse(i)
    }

    pub fn parse_literal(input: Input<'a>) -> B2PResult<'a, Self> {
        Primitive::parse_primitive
            .map(|p| Self::Literal(p))
            .parse(input)
    }

    pub fn parse_tuple(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "tuple-expr",
            separated_pair(
                preceded(
                    permutation((tag(TUPLE_START_KW), multispace0)),
                    context("tuple-fst-expr", spanned(Self::parse_expr)),
                ),
                permutation((tag(TUPLE_DELIMITER_KW), multispace0)),
                terminated(
                    context("tuple-snd-expr", spanned(Self::parse_expr)),
                    permutation((tag(TUPLE_END_KW), multispace0)),
                ),
            ),
        )
        .map(|(fst, snd)| Self::Tuple(Box::new(fst), Box::new(snd)))
        .parse(input)
    }

    pub fn parse_list(input: Input<'a>) -> B2PResult<'a, Self> {
        terminated(
            preceded(
                context("list-start", tag(LIST_START_KW)),
                separated_list0(
                    context(
                        "list-delimiter",
                        permutation((tag(LIST_DELIMITER_KW), multispace0)),
                    ),
                    context("list-element", spanned(Self::parse_expr)),
                ),
            ),
            context("list-end", permutation((tag(LIST_END_KW), multispace0))),
        )
        .map(|xs| Self::List(xs))
        .parse(input)
    }

    pub fn parse_variable(input: Input<'a>) -> B2PResult<'a, Self> {
        match parse_qualified_identifier.parse(input)? {
            // TODO: Figure out a better way to not allow keywords as identifiers
            (_, ident)
                if matches!(
                    ident.to_string().as_str(),
                    STRUCT_KW | WHEN_STATEMENT_CONDITION_END_KW
                ) =>
            {
                Err(nom::Err::Error(B2PError::from_external_error(
                    input,
                    ErrorKind::Fail,
                    "not valid identifier",
                )))
            }
            (rem, NIL_VAL_KW) => Ok((rem, Self::Nil)),
            (rem, ident) => Ok((rem, Self::Variable(ident))),
        }
    }

    pub fn parse_group(input: Input<'a>) -> B2PResult<'a, Self> {
        let (rem, expr) = delimited(
            tag(GROUP_START_KW),
            spanned(Self::parse_expr),
            tag(GROUP_END_KW),
        )
        .parse(input)?;
        Ok((rem, Self::Group(Box::new(expr))))
    }

    pub fn parse_receiver(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "method-receiver",
            alt((
                Self::parse_struct_field_accessing,
                Self::parse_enum,
                Self::parse_function_call,
                Self::parse_literal,
                Self::parse_group,
                Self::parse_tuple,
                Self::parse_list,
                Self::parse_struct,
                Self::parse_variable,
            )),
        )
        .parse(input)
    }

    pub fn parse_method_call(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "method-call",
            (
                Self::parse_function_call,
                preceded(
                    (multispace1, tag(FUNCTION_RECEIVER_KW), multispace1),
                    spanned(Self::parse_receiver),
                ),
                opt(preceded(
                    (multispace1, tag(FUNCTION_RECEIVER_SKILL_KW), multispace1),
                    spanned(parse_qualified_identifier),
                )),
            ),
        )
        .map(|(call, receiver, skill)| match call {
            Self::FunctionCall { ident, arguments } => Self::MethodCall {
                ident,
                arguments,
                receiver: Box::new(receiver),
                skill,
            },
            _ => unreachable!("parse_function_call should only return functioncall"),
        })
        .parse(input)
    }

    pub fn parse_function_call(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "parse-function-call",
            (
                spanned(parse_qualified_identifier),
                context(
                    "function-arguments",
                    alt((
                        tag(FUNCTION_CALL_START_KW)
                            .and(multispace0.and(tag(FUNCTION_CALL_END_KW)))
                            .map(|_| Vec::new()),
                        parse_poly_list_with(
                            FUNCTION_CALL_START_KW,
                            FUNCTION_CALL_DELIMITER_KW,
                            FUNCTION_CALL_END_KW,
                            spanned(Self::parse_expr),
                        ),
                        delimited(
                            tag(FUNCTION_CALL_START_KW).and(multispace0),
                            spanned(Self::parse_expr),
                            multispace0.and(tag(FUNCTION_CALL_END_KW)),
                        )
                        .map(|x| vec![x]),
                    )),
                ),
            ),
        )
        .map(|(ident, arguments)| Self::FunctionCall { ident, arguments })
        .parse(input)
    }

    pub fn parse_struct(input: Input<'a>) -> B2PResult<'a, Self> {
        let (i, ident) = preceded(
            tag(STRUCT_KW),
            preceded(space0, spanned(parse_qualified_identifier)),
        )
        .parse(input)?;
        let (rem, field_implementations) = terminated(
            preceded(
                multispace0,
                preceded(
                    tag(STRUCT_START_KW),
                    many0(preceded(multispace0, Self::parse_struct_field)),
                ),
            ),
            preceded(multispace0, tag(STRUCT_END_KW)),
        )
        .parse(i)?;
        Ok((
            rem,
            Self::Struct {
                ident: Spanned::new(ident.span, Reference::written(ident.node)),
                field_implementations: field_implementations.into_iter().collect(),
            },
        ))
    }

    pub fn parse_struct_field_accessing(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "struct-field-accessing",
            (
                spanned(parse_qualified_identifier),
                tag(STRUCT_FIELD_ACCESS_KW),
                spanned(parse_identifier),
            ),
        )
        .map(|(identifier, _, field)| Self::StructFieldAccessing {
            ident: identifier,
            field,
        })
        .parse(input)
    }

    pub fn parse_struct_field(
        input: Input<'a>,
    ) -> B2PResult<'a, (Spanned<&'a str>, Spanned<Self>)> {
        pair(
            pair(
                preceded(
                    tag(STRUCT_FIELD_IMPL_KW),
                    preceded(space0, spanned(parse_identifier)),
                ),
                preceded(
                    space0,
                    preceded(
                        tag(STRUCT_FIELD_ASSIGNMENT_KW),
                        preceded(space0, spanned(Self::parse_expr)),
                    ),
                ),
            ),
            tag(STRUCT_FIELD_END_KW),
        )
        .map(|(f, _)| f)
        .parse(input)
    }

    pub fn parse_enum(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "enum",
            (
                spanned(parse_qualified_identifier),
                tag(ENUM_INDEXING_KW),
                spanned(parse_identifier),
                opt(parse_poly_list_with(
                    FUNCTION_PARAMETERS_START_KW,
                    FUNCTION_PARAMETERS_DELIMITER_KW,
                    FUNCTION_PARAMETERS_END_KW,
                    spanned(Self::parse_expr),
                ))
                .map(|x| x.unwrap_or_default()),
            ),
        )
        .map(|(identifier, _, instance, values)| Self::Enum {
            ident: Spanned::new(identifier.span, Reference::written(identifier.node)),
            instance,
            values,
        })
        .parse(input)
    }

    pub fn bool(bool: bool) -> Self {
        Self::Literal(Primitive::Bool(bool))
    }
}

impl<'a> ToB2 for PExpr<'a> {
    fn to_b2(&self) -> String {
        match self {
            PExpr::Literal(primitive) => primitive.to_b2(),
            PExpr::Tuple(fst, snd) => format!(
                "{}{}{}{}{}",
                TUPLE_START_KW,
                fst.to_b2(),
                TUPLE_DELIMITER_KW,
                snd.to_b2(),
                TUPLE_END_KW
            ),
            PExpr::List(xs) => format!(
                "{}{}{}",
                LIST_START_KW,
                xs.iter()
                    .map(|x| x.to_b2())
                    .collect::<Vec<_>>()
                    .join(LIST_DELIMITER_KW),
                LIST_END_KW
            ),
            PExpr::Variable(xs) => xs.to_string(),
            PExpr::Group(x) => format!("{}{}{}", GROUP_START_KW, x.to_b2(), GROUP_END_KW),
            PExpr::FunctionCall {
                ident: identifier,
                arguments,
            } => format!(
                "{}{}{}{}",
                identifier,
                FUNCTION_CALL_START_KW,
                arguments
                    .iter()
                    .map(|a| a.to_b2())
                    .collect::<Vec<_>>()
                    .join(FUNCTION_CALL_DELIMITER_KW),
                FUNCTION_CALL_END_KW
            ),
            PExpr::MethodCall {
                ident,
                arguments,
                receiver,
                skill,
            } => format!(
                "{}{}{}{} {FUNCTION_RECEIVER_KW} {}{}",
                ident,
                FUNCTION_CALL_START_KW,
                arguments
                    .iter()
                    .map(|a| a.to_b2())
                    .collect::<Vec<_>>()
                    .join(FUNCTION_CALL_DELIMITER_KW),
                FUNCTION_CALL_END_KW,
                receiver.to_b2(),
                skill
                    .as_ref()
                    .map(|s| format!(" {FUNCTION_RECEIVER_SKILL_KW} {s}"))
                    .unwrap_or_default()
            ),
            PExpr::Op(op) => op.to_b2(),
            PExpr::Struct {
                ident: identifier,
                field_implementations,
            } => format!(
                "{STRUCT_KW} {identifier} {STRUCT_START_KW} {} {STRUCT_END_KW}",
                field_implementations
                    .iter()
                    .map(|(f, v)| format!("{STRUCT_FIELD_IMPL_KW} {f} {}", v.to_b2()))
                    .collect::<Vec<_>>()
                    .join(STRUCT_FIELD_END_KW)
            ),
            PExpr::StructFieldAccessing {
                ident: identifier,
                field,
            } => {
                format!("{identifier}{STRUCT_FIELD_ACCESS_KW}{field}")
            }
            PExpr::Enum {
                ident: identifier,
                instance,
                values,
            } => {
                if values.is_empty() {
                    format!("{identifier}{ENUM_INDEXING_KW}{instance}")
                } else {
                    format!(
                        "{identifier}{ENUM_INDEXING_KW}{instance}{FUNCTION_PARAMETERS_START_KW}{}{FUNCTION_PARAMETERS_END_KW}",
                        values
                            .into_iter()
                            .map(|e| e.to_b2())
                            .collect::<Vec<_>>()
                            .join(FUNCTION_PARAMETERS_DELIMITER_KW)
                    )
                }
            }
            PExpr::Nil => NIL_VAL_KW.to_string(),
        }
    }
}

impl<'a> From<&'a str> for PExpr<'a> {
    fn from(value: &'a str) -> Self {
        PExpr::Literal(value.into())
    }
}

impl<'a> From<i32> for PExpr<'a> {
    fn from(value: i32) -> Self {
        PExpr::Literal(value.into())
    }
}

impl<'a> From<bool> for PExpr<'a> {
    fn from(value: bool) -> Self {
        PExpr::Literal(value.into())
    }
}

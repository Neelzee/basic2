use crate::utils::{B2PResult, Input};
use common::{
    AsB2Type, ToB2,
    consts::pexprs::{FLOAT_DOT_KW, FLOAT_KW, STRING_CHAR_KW, STRING_KW},
    types::Type,
};
use nom::{
    Parser,
    branch::alt,
    bytes::complete::{tag, take_till},
    character::complete::digit1,
    combinator::{opt, recognize},
    error::context,
    number::complete::float,
    sequence::{delimited, terminated},
};
use nom_language::error::{VerboseError, VerboseErrorKind};
use std::ops::Neg;

#[derive(Debug, PartialEq, Clone)]
pub enum Primitive {
    Int(i32),
    Float(f32),
    Str(String),
    Bool(bool),
}

impl<'a> Primitive {
    pub fn parse_primitive(input: Input<'a>) -> B2PResult<'a, Self> {
        alt((
            Self::parse_str,
            Self::parse_float,
            Self::parse_int,
            Self::parse_bool,
        ))
        .parse(input)
    }

    pub fn parse_bool(input: Input) -> B2PResult<Self> {
        alt((
            tag("TRUE").map(|_| Self::Bool(true)),
            tag("FALSE").map(|_| Self::Bool(false)),
        ))
        .parse(input)
    }

    pub fn parse_int(input: Input) -> B2PResult<Self> {
        let (i, negative) = is_negative.parse(input)?;
        let (rest, digits) = digit1.parse(i)?;
        let text = if negative {
            format!("-{digits}")
        } else {
            digits.to_string()
        };
        match text.parse::<i32>() {
            Ok(n) => Ok((rest, Self::Int(n))),
            Err(_) => Err(nom::Err::Failure(VerboseError {
                errors: vec![(
                    input,
                    VerboseErrorKind::Context("integer literal out of range for INT"),
                )],
            })),
        }
    }

    pub fn parse_float(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "primitive-float",
            (
                is_negative,
                recognize(alt((
                    terminated(digit1, tag(FLOAT_KW)),
                    delimited(tag(FLOAT_DOT_KW), digit1, opt(tag(FLOAT_KW))),
                    terminated(
                        recognize((digit1, tag(FLOAT_DOT_KW), digit1)),
                        opt(tag(FLOAT_KW)),
                    ),
                )))
                .and_then(float),
            ),
        )
        .map(|(negative, val)| Self::Float(if negative { val.neg() } else { val }))
        .parse(input)
    }

    pub fn parse_str(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "string-primitive",
            delimited(
                context("string-start", tag(STRING_KW)),
                context("string-content", take_till(|c| c == STRING_CHAR_KW)),
                context("string-end", tag(STRING_KW)),
            ),
        )
        .map(|s: Input<'a>| Self::Str(s.to_string()))
        .parse(input)
    }
}

impl<'a> ToB2 for Primitive {
    fn to_b2(&self) -> String {
        match self {
            Primitive::Int(i) => i.to_string(),
            Primitive::Float(i) => i.to_string(),
            Primitive::Str(i) => format!("\"{i}\""),
            Primitive::Bool(i) if !i => "FALSE".to_string(),
            Primitive::Bool(_) => "TRUE".to_string(),
        }
    }
}

fn is_negative(input: Input) -> B2PResult<bool> {
    opt(alt((tag("+"), tag("-"))))
        .map(|o| o.is_some_and(|s: Input| s.to_string() == "-"))
        .parse(input)
}

impl<'a> From<i32> for Primitive {
    fn from(value: i32) -> Self {
        Self::Int(value)
    }
}

impl<'a> From<&'a str> for Primitive {
    fn from(value: &'a str) -> Self {
        Self::Str(value.to_string())
    }
}

impl<'a> From<bool> for Primitive {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl<'a> AsB2Type<'a> for Primitive {
    fn as_b2_type(&self) -> Type<'a> {
        match self {
            Primitive::Int(_) => Type::int(),
            Primitive::Float(_) => Type::float(),
            Primitive::Str(_) => Type::str(),
            Primitive::Bool(_) => Type::bool(),
        }
    }
}

use crate::{
    pexpr::PExpr,
    pstmt::PStmt,
    utils::{B2PError, B2PResult, Input},
};
use common::{
    consts::pstms::{
        ASSIGNMENT_KW, MODULE_PATH_KW, MULTI_LINE_COMMENT_END_KW, MULTI_LINE_COMMENT_START_KW,
        SINGLE_LINE_COMMENT_END_KW, SINGLE_LINE_COMMENT_KW, UNUSED_IDENTIFIER_KW,
    },
    spanned::{Span, Spanned},
};
use nom::{
    Parser,
    branch::{alt, permutation},
    bytes::complete::{tag, take_till, take_until},
    character::complete::{alpha1, alphanumeric1, multispace0, multispace1, space0},
    combinator::{eof, opt, recognize},
    error::context,
    multi::{many0, separated_list0},
    sequence::{delimited, pair, preceded, terminated},
};

pub fn parse_identifier<'a>(input: Input<'a>) -> B2PResult<'a, &'a str> {
    context(
        "identifier",
        recognize((
            alt((tag(UNUSED_IDENTIFIER_KW), alpha1)),
            many0(alt((alphanumeric1, tag(UNUSED_IDENTIFIER_KW)))),
        )),
    )
    .map(|s: Input<'a>| -> &'a str { &s })
    .parse(input)
}

pub fn parse_qualified_identifier<'a>(input: Input<'a>) -> B2PResult<'a, &'a str> {
    context(
        "qualified-identifier",
        recognize((
            parse_identifier,
            many0((tag(MODULE_PATH_KW), parse_identifier)),
        )),
    )
    .map(|s: Input<'a>| -> &'a str { &s })
    .parse(input)
}

/// Parses a list-like input, with a specified start, end and delimiter. The delimiter includes multispace0
/// ```rust
/// use parser::{utils::{helper_parsers::parse_poly_list_with, Input}, ptypes::TypeParser};
/// use common::types::{Type, MonoType};
/// use nom::Parser;
///
/// let input = "(INT, STR, BOOL)";
/// let result = parse_poly_list_with("(", ",", ")", TypeParser::parse_type).parse(Input::new(input));
/// assert!(result.is_ok(), "{result:?}");
/// assert_eq!(result.unwrap().0.to_string(), "");
///
/// let other_input = "(INT, STR, BOOL) some-other-string";
/// let result = parse_poly_list_with("(", ",", ")", TypeParser::parse_type).parse(Input::new(other_input));
/// assert!(result.is_ok(), "{result:?}");
/// assert_eq!(result.unwrap().0.to_string(), " some-other-string");
///
///
/// let other_input = "(INT) some-other-string";
/// let result = parse_poly_list_with("(", ",", ")", TypeParser::parse_type).parse(Input::new(other_input));
/// assert!(result.is_ok(), "{result:?}");
/// assert_eq!(result.unwrap().1, vec![Type::Mono(MonoType::Int)]);
///
///
/// let other_input = "INT some-other-string";
/// let result = parse_poly_list_with("(", ",", ")", TypeParser::parse_type).parse(Input::new(other_input));
/// assert!(result.is_err(), "{result:?}");
///
/// ```
pub fn parse_poly_list_with<'a, P>(
    start: &'static str,
    delimiter: &'static str,
    end: &'static str,
    parser: P,
) -> impl Parser<Input<'a>, Output = Vec<P::Output>, Error = P::Error>
where
    P: Parser<Input<'a>>,
{
    terminated(
        preceded(
            pair(tag(start), multispace0),
            separated_list0(
                permutation((multispace0, tag(delimiter), multispace0)),
                parser,
            ),
        ),
        preceded(multispace0, tag(end)),
    )
}

pub fn parse_parameters<'a>(
    input: Input<'a>,
) -> B2PResult<'a, (Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)> {
    context(
        "parse-parameters",
        pair(
            context("parse-parameter-identifier", spanned(parse_identifier)),
            context(
                "parse-parameter-optional-default-argument",
                opt(preceded(
                    space0,
                    preceded(
                        context("parameter-default-argument-assignment", tag(ASSIGNMENT_KW)),
                        preceded(space0, spanned(PExpr::parse_expr)),
                    ),
                )),
            ),
        ),
    )
    .parse(input)
}

pub fn parse_comments(input: Input) -> B2PResult<Input> {
    context(
        "parse-comments",
        alt((parse_multi_comment, parse_single_comment)),
    )
    .parse(input)
}

pub fn parse_multi_comment(input: Input) -> B2PResult<Input> {
    context(
        "parse-multi-comment",
        delimited(
            (tag(MULTI_LINE_COMMENT_START_KW), multispace0),
            take_until(MULTI_LINE_COMMENT_END_KW),
            (tag(MULTI_LINE_COMMENT_END_KW), multispace0),
        ),
    )
    .parse(input)
}

pub fn parse_single_comment(input: Input) -> B2PResult<Input> {
    context(
        "parse-single-comment",
        terminated(
            preceded(
                space0,
                preceded(
                    tag(SINGLE_LINE_COMMENT_KW),
                    alt((take_till(|c| c == '\n'), eof)),
                ),
            ),
            alt((tag(SINGLE_LINE_COMMENT_END_KW), eof)),
        ),
    )
    .parse(input)
}

pub fn parse_statements(input: Input) -> B2PResult<Vec<PStmt>> {
    context(
        "multi-statement",
        many0(alt((
            consume_comments_and_multispace.map(|_| None),
            context("-statement", PStmt::parse_statement).map(|x| Some(x)),
        ))),
    )
    .map(|xs| xs.into_iter().filter_map(|x| x).collect())
    .parse(input)
}

pub fn consume_comments_and_multispace(input: Input) -> B2PResult<()> {
    context(
        "consume-comments-multiline",
        alt((multispace1, parse_comments)),
    )
    .map(|_| ())
    .parse(input)
}

pub fn spanned<'a, O>(
    mut inner: impl Parser<Input<'a>, Output = O, Error = B2PError<'a>>,
) -> impl FnMut(Input<'a>) -> B2PResult<'a, Spanned<O>> {
    move |input| {
        let start = input.location_offset();
        let (rest, node) = inner.parse(input)?;
        let end = rest.location_offset();
        Ok((
            rest,
            Spanned {
                node,
                span: Span { start, end },
            },
        ))
    }
}

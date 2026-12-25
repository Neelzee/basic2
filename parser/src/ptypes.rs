use crate::utils::{
    B2PError, B2PResult, Input,
    helper_parsers::{parse_identifier, parse_poly_list_with, parse_qualified_identifier, spanned},
};
use common::{
    consts::{
        pstms::{
            ENUM_INDEXING_KW,
            fns::{
                FUNCTION_GENERIC_SKILL_KW, FUNCTION_GENERICS_DELIMITER_KW,
                FUNCTION_GENERICS_END_KW, FUNCTION_GENERICS_START_KW, FUNCTION_TYPE_ARROW_KW,
                FUNCTION_TYPE_END_KW, FUNCTION_TYPE_START_KW,
            },
        },
        types::{
            BOOL_TYPE_KW, FLOAT_TYPE_KW, INT_TYPE_KW, LIST_END_KW, LIST_START_KW, NIL_TYPE_KW,
            SELF_TYPE_KW, STR_TYPE_KW, TUPLE_DELIMITER_KW, TUPLE_END_KW, TUPLE_START_KW,
        },
    },
    identifier::Reference,
    spanned::{Span, Spanned},
    types::{GenericArg, MonoType, PolyType, Type},
};
use nom::{
    Parser,
    branch::alt,
    bytes::complete::tag,
    character::complete::{multispace0, multispace1, space0},
    combinator::opt,
    error::{ErrorKind, ParseError, context},
    multi::separated_list1,
    sequence::{delimited, pair, preceded, separated_pair, terminated},
};

pub struct TypeParser;

impl<'a> TypeParser {
    pub fn parse_type(input: Input<'a>) -> B2PResult<'a, Type> {
        alt((
            TypeParser::parse_function_type,
            TypeParser::parse_type_excl_fn,
        ))
        .parse(input)
    }

    pub fn parse_type_excl_fn(input: Input<'a>) -> B2PResult<'a, Type> {
        alt((
            tag(NIL_TYPE_KW).map(|_| Type::Mono(MonoType::Nil)),
            tag(STR_TYPE_KW).map(|_| Type::Mono(MonoType::Str)),
            tag(INT_TYPE_KW).map(|_| Type::Mono(MonoType::Int)),
            tag(FLOAT_TYPE_KW).map(|_| Type::Mono(MonoType::Float)),
            tag(BOOL_TYPE_KW).map(|_| Type::Mono(MonoType::Bool)),
            TypeParser::parse_tuple_type,
            TypeParser::parse_list,
            TypeParser::parse_enum_variant,
            TypeParser::parse_self_type,
            TypeParser::parse_type_var_gen,
            TypeParser::parse_type_var,
        ))
        .parse(input)
    }

    pub fn parse_tuple_type(input: Input<'a>) -> B2PResult<'a, Type> {
        context(
            "tuple-type-parsing",
            separated_pair(
                context(
                    "tuple-type-fst",
                    preceded(
                        preceded(multispace0, tag(TUPLE_START_KW)),
                        preceded(multispace0, spanned(TypeParser::parse_type)),
                    ),
                ),
                preceded(multispace0, tag(TUPLE_DELIMITER_KW)),
                context(
                    "tuple-type-snd",
                    terminated(
                        preceded(multispace0, spanned(TypeParser::parse_type)),
                        preceded(multispace0, tag(TUPLE_END_KW)),
                    ),
                ),
            )
            .map(|(fst, snd)| {
                Type::Poly(PolyType::Tuple {
                    fst: Box::new(fst),
                    snd: Box::new(snd),
                })
            }),
        )
        .parse(input)
    }

    pub fn parse_list(input: Input<'a>) -> B2PResult<'a, Type> {
        context(
            "list-type-parsing",
            delimited(
                pair(tag(LIST_START_KW), space0),
                spanned(TypeParser::parse_type),
                pair(space0, tag(LIST_END_KW)),
            )
            .map(|t| Type::Poly(PolyType::List(Box::new(t)))),
        )
        .parse(input)
    }

    pub fn parse_type_var(input: Input<'a>) -> B2PResult<'a, Type<'a>> {
        context("type-var", spanned(parse_qualified_identifier))
            .map(|s| Type::Mono(MonoType::TypeVar(s)))
            .parse(input)
    }

    pub fn parse_type_var_gen(input: Input<'a>) -> B2PResult<'a, Type<'a>> {
        context(
            "type-var-with-generics",
            (
                spanned(parse_qualified_identifier),
                context(
                    "generics",
                    delimited(
                        (multispace0, tag(FUNCTION_GENERICS_START_KW), multispace0),
                        separated_list1(
                            (
                                multispace0,
                                tag(FUNCTION_GENERICS_DELIMITER_KW),
                                multispace0,
                            ),
                            (
                                spanned(TypeParser::parse_type),
                                opt(preceded(
                                    (multispace1, tag(FUNCTION_GENERIC_SKILL_KW), multispace1),
                                    spanned(parse_identifier),
                                )),
                            )
                                .map(|(ty, bound)| GenericArg::new(ty, bound)),
                        ),
                        (multispace0, tag(FUNCTION_GENERICS_END_KW), multispace0),
                    ),
                ),
            ),
        )
        .map(|(ident, gens)| {
            Type::Mono(MonoType::TypeVarGen {
                ident: Spanned::new(ident.span, Reference::written(ident.node)),
                generics: gens,
            })
        })
        .parse(input)
    }

    pub fn parse_self_type(input: Input<'a>) -> B2PResult<'a, Type<'a>> {
        context("self-type", tag(SELF_TYPE_KW))
            .map(|_| Type::Mono(MonoType::SelfType))
            .parse(input)
    }

    pub fn fold_funs(mut xs: Vec<Spanned<Type>>) -> Result<Type, ()> {
        let last = xs.pop().ok_or(())?;
        if xs.is_empty() {
            return Err(());
        }
        let folded = xs.into_iter().rev().fold(last, |out, inp| Spanned {
            span: Span {
                start: inp.span.start,
                end: out.span.end,
            },
            node: Type::Poly(PolyType::FnType {
                input: Box::new(inp),
                output: Box::new(out),
            }),
        });
        Ok(folded.node)
    }

    pub fn parse_function_type(input: Input<'a>) -> B2PResult<'a, Type> {
        let (rem, res) = context(
            "function-type",
            alt((
                delimited(
                    (tag(FUNCTION_TYPE_START_KW), multispace0),
                    separated_pair(
                        context(
                            "input-type",
                            spanned(TypeParser::parse_type_excl_fn).map(|t| Box::new(t)),
                        ),
                        context(
                            "function-arrow",
                            (multispace0, tag(FUNCTION_TYPE_ARROW_KW), multispace0),
                        ),
                        context(
                            "output-type",
                            spanned(TypeParser::parse_type).map(|t| Box::new(t)),
                        ),
                    ),
                    (multispace0, tag(FUNCTION_TYPE_END_KW)),
                )
                .map(|(input, output)| Ok(Type::Poly(PolyType::FnType { input, output }))),
                parse_poly_list_with(
                    FUNCTION_TYPE_START_KW,
                    FUNCTION_TYPE_ARROW_KW,
                    FUNCTION_TYPE_END_KW,
                    spanned(TypeParser::parse_type),
                )
                .map(|xs| TypeParser::fold_funs(xs)),
            )),
        )
        .parse(input)?;

        match res {
            Ok(res) => Ok((rem, res)),
            Err(_) => Err(nom::Err::Error(B2PError::from_error_kind(
                input,
                ErrorKind::Fail,
            ))),
        }
    }

    pub fn parse_enum_variant(input: Input<'a>) -> B2PResult<'a, Type> {
        context(
            "enum-variant",
            separated_pair(
                spanned(parse_identifier),
                tag(ENUM_INDEXING_KW),
                spanned(parse_identifier),
            ),
        )
        .map(|(e, v)| {
            Type::Mono(MonoType::EnumVariant(
                Spanned::new(e.span, Reference::written(e.node)),
                v,
            ))
        })
        .parse(input)
    }
}

use crate::{
    common::binop::BinOp,
    pexpr::PExpr,
    pstmt::{
        Export, ExportItem, FunDeclComps, FunImplComps, Import, ImportItem, ImportKind, PStmt,
        decls::{
            Decl,
            variants::{FunctionDeclaration, VariableDeclarationAssignment},
        },
        when_match::WhenMatch,
    },
    ptypes::TypeParser,
    utils::{
        B2PError, B2PResult, Input,
        helper_parsers::{
            parse_comments, parse_identifier, parse_parameters, parse_poly_list_with,
            parse_qualified_identifier, parse_statements, spanned,
        },
    },
};
use common::{
    consts::{
        pexprs::{LIST_UNPACKING_KW, UNPACK_KW},
        pstms::{
            ASSIGNMENT_KW, BLOCK_STATEMENT_END_KW, BLOCK_STATEMENT_START_KW, BREAK_STMT_KW,
            CONTINUE_STMT_KW, END_STMT_KW, ENUM_END_KW, ENUM_START_KW, EXPORT_GIVE_KW, EXPORT_KW,
            FOR_BODY_START_KW, FOR_CONDITION_END_KW, FOR_CONDITION_START_KW, FOR_END_KW,
            FOR_START_KW, IF_STATEMENT_BODY_START_KW, IF_STATEMENT_END_KW, IF_STATEMENT_START_KW,
            IMPORT_BLOCK_END_KW, IMPORT_BLOCK_START_KW, IMPORT_DISGUISE_KW, IMPORT_DISGUISE_TO_KW,
            IMPORT_KIND_FUNCTION_KW, IMPORT_KIND_MODULE_KW, IMPORT_KIND_SKILL_KW,
            IMPORT_KIND_TYPE_KW, IMPORT_KIND_VARIABLE_KW, IMPORT_MODULE_KW, IMPORT_MODULE_SND_KW,
            IMPORT_GREEDY_KW, IMPORT_RENAME_KW, IMPORT_RENAME_SND_KW, IMPORT_TAKE_KW, MODULE_PATH_KW, NATIVE_IMPL_KW,
            RETURN_STMT_KW, TYPE_ALIAS_KW, VARIABLE_DECLARATION_KW, VARIABLE_REASIGNMENT_KW,
            VARIABLE_TYPE_START_KW, WHILE_STATEMENT_BODY_START_KW, WHILE_STATEMENT_END_KW,
            WHILE_STATEMENT_START_KW,
            fns::{
                FUNCTION_BODY_END_KW, FUNCTION_DECLARATION_KW, FUNCTION_GENERIC_SKILL_KW,
                FUNCTION_GENERIC_SKILL_SEP_KW, FUNCTION_GENERICS_DELIMITER_KW,
                FUNCTION_GENERICS_END_KW, FUNCTION_GENERICS_START_KW, FUNCTION_IMPLEMENTATION_KW,
                FUNCTION_IMPLEMENTATION_START_KW, FUNCTION_INVOCATION_END,
                FUNCTION_INVOCATION_START_KW, FUNCTION_PARAMETERS_DELIMITER_KW,
                FUNCTION_PARAMETERS_END_KW, FUNCTION_PARAMETERS_START_KW, NATIVE_FUNCTION_KW,
            },
            skill::{
                SKILL_DECL_BODY_END_KW, SKILL_DECL_BODY_START_KW, SKILL_DECL_KW,
                SKILL_IMPL_BODY_END_KW, SKILL_IMPL_BODY_START_KW, SKILL_IMPL_KW,
                SKILL_PREREQUISITE_KW, SKILL_PREREQUISITE_SEP_KW,
            },
            structs::{
                STRUCT_DECL_KW, STRUCT_END_KW, STRUCT_FIELD_ACCESS_KW, STRUCT_FIELD_DECL_KW,
                STRUCT_KW,
            },
            when::{
                WHEN_STATEMENT_BODY_END_KW, WHEN_STATEMENT_BODY_START_KW, WHEN_STATEMENT_START_KW,
            },
        },
        types::{
            LIST_DELIMITER_KW, LIST_END_KW, LIST_START_KW, TUPLE_DELIMITER_KW, TUPLE_END_KW,
            TUPLE_START_KW,
        },
    },
    spanned::{Span, Spanned},
    types::Type,
};
use nom::{
    Parser,
    branch::alt,
    bytes::complete::tag,
    character::complete::{alphanumeric1, multispace0, multispace1, space0},
    combinator::{not, opt, peek, verify},
    error::{ErrorKind, ParseError, context},
    multi::{many, many0, many1, separated_list0, separated_list1},
    sequence::{delimited, pair, preceded, terminated},
};

impl<'a> PStmt<'a> {
    pub fn parse_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "statements",
            alt([
                Self::parse_type_alias,
                Self::parse_list_reassignment,
                Self::parse_tuple_unpacking,
                Self::parse_list_unpacking,
                Self::parse_struct_unpacking,
                Self::parse_variable_declaration,
                Self::parse_variable_declaration_assignment,
                Self::parse_struct_field_reassignment,
                Self::parse_variable_reassignment,
                Self::parse_if_statement,
                Self::parse_while_statement,
                Self::parse_when_statement,
                Self::parse_native_function_declaration,
                Self::parse_function_declaration,
                Self::parse_function_implementation,
                Self::parse_block_statement,
                Self::parse_function_invocation,
                Self::parse_struct_declaration,
                Self::parse_break,
                Self::parse_return,
                Self::parse_import_module,
                Self::parse_export_statement,
                Self::parse_for_statement,
                Self::parse_enum_declaration,
                Self::parse_skill_decl,
                Self::parse_skill_impl,
                Self::parse_continue,
            ]),
        )
        .parse(input)
    }

    pub fn parse_by_instinct(input: Input<'a>) -> B2PResult<'a, Self> {
        delimited(multispace0, tag(NATIVE_IMPL_KW), tag(END_STMT_KW))
            .map(|_| Self::ByInstinct)
            .parse(input)
    }

    pub fn parse_break(input: Input<'a>) -> B2PResult<'a, Self> {
        delimited(multispace0, tag(BREAK_STMT_KW), tag(END_STMT_KW))
            .map(|_| Self::Break)
            .parse(input)
    }

    pub fn parse_continue(input: Input<'a>) -> B2PResult<'a, Self> {
        delimited(multispace0, tag(CONTINUE_STMT_KW), tag(END_STMT_KW))
            .map(|_| Self::Continue)
            .parse(input)
    }

    pub fn parse_return(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "return",
            delimited(
                preceded(multispace0, context("return-kw", tag(RETURN_STMT_KW))),
                context(
                    "return-value",
                    opt(preceded(space0, spanned(PExpr::parse_expr))),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map(|value| Self::Return { value })
        .parse(input)
    }

    pub fn parse_variable_declaration(input: Input<'a>) -> B2PResult<'a, Self> {
        delimited(
            preceded(multispace0, tag(VARIABLE_DECLARATION_KW)),
            (
                preceded(multispace0, spanned(parse_identifier)),
                preceded(
                    (multispace0, tag(VARIABLE_TYPE_START_KW), multispace0),
                    spanned(TypeParser::parse_type),
                ),
            ),
            tag(END_STMT_KW),
        )
        .map(|(identifier, variable_type)| Self::new_var_decl(identifier, variable_type))
        .parse(input)
    }

    pub fn parse_variable_declaration_assignment(input: Input<'a>) -> B2PResult<'a, Self> {
        delimited(
            preceded(multispace0, tag(VARIABLE_DECLARATION_KW)),
            (
                preceded(multispace0, spanned(parse_identifier)),
                preceded(
                    multispace0,
                    opt(preceded(
                        (tag(VARIABLE_TYPE_START_KW), multispace0),
                        spanned(TypeParser::parse_type),
                    )),
                ),
                preceded(
                    (multispace0, tag(VARIABLE_REASIGNMENT_KW)),
                    preceded(multispace0, spanned(PExpr::parse_expr)),
                ),
            ),
            tag(END_STMT_KW),
        )
        .map(|(identifier, variable_type, value)| {
            Self::new_var_decl_ass(identifier, variable_type, value)
        })
        .parse(input)
    }

    fn _parse_variable_declaration_assignment(
        input: Input<'a>,
    ) -> B2PResult<'a, VariableDeclarationAssignment<'a>> {
        delimited(
            preceded(multispace0, tag(VARIABLE_DECLARATION_KW)),
            (
                preceded(multispace0, spanned(parse_identifier)),
                preceded(
                    multispace0,
                    opt(preceded(
                        (tag(VARIABLE_TYPE_START_KW), multispace0),
                        spanned(TypeParser::parse_type),
                    )),
                ),
                preceded(
                    (multispace0, tag(VARIABLE_REASIGNMENT_KW)),
                    preceded(multispace0, spanned(PExpr::parse_expr)),
                ),
            ),
            tag(END_STMT_KW),
        )
        .map(
            |(identifier, variable_type, value)| VariableDeclarationAssignment {
                identifier,
                variable_type,
                value,
            },
        )
        .parse(input)
    }

    pub fn parse_struct_field_reassignment(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "struct-field-accessing",
            (
                spanned(parse_identifier),
                tag(STRUCT_FIELD_ACCESS_KW),
                spanned(parse_identifier),
                Self::parse_reasignment,
                delimited(multispace0, spanned(PExpr::parse_expr), tag(END_STMT_KW)),
            ),
        )
        .map(
            |(ident, _, field, reassignment, new_value)| Self::StructFieldReassignment {
                ident,
                field,
                reassignment,
                new_value,
            },
        )
        .parse(input)
    }

    fn parse_reasignment(input: Input<'a>) -> B2PResult<'a, Option<Spanned<BinOp>>> {
        context(
            "reassignment",
            terminated(
                preceded(space0, opt(spanned(BinOp::parse_symbol))),
                tag(VARIABLE_REASIGNMENT_KW),
            ),
        )
        .parse(input)
    }

    fn _parse_variable_reassignment(
        input: Input<'a>,
    ) -> B2PResult<'a, VariableDeclarationAssignment<'a>> {
        context(
            "parse-variable-reassignment",
            preceded(
                multispace0,
                terminated(
                    (
                        spanned(parse_identifier),
                        Self::parse_reasignment,
                        preceded(space0, spanned(PExpr::parse_expr)),
                    ),
                    tag(END_STMT_KW),
                ),
            ),
        )
        .map(|(ident, _, value)| VariableDeclarationAssignment {
            identifier: ident,
            variable_type: None,
            value,
        })
        .parse(input)
    }

    pub fn parse_variable_reassignment(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "parse-variable-reassignment",
            preceded(
                multispace0,
                terminated(
                    (
                        spanned(parse_identifier),
                        Self::parse_reasignment,
                        preceded(space0, spanned(PExpr::parse_expr)),
                    ),
                    tag(END_STMT_KW),
                ),
            ),
        )
        .map(
            |(ident, reassignment, new_value)| Self::VariableReassignment {
                ident,
                reassignment,
                new_value,
            },
        )
        .parse(input)
    }

    pub fn parse_if_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        let (i, _whitespace) = multispace0.parse(input)?;
        let (i, condition) = preceded(
            tag(IF_STATEMENT_START_KW),
            delimited(space0, spanned(PExpr::parse_expr), space0),
        )
        .parse(i)?;
        let (i, _then_kw) = preceded(multispace0, tag(IF_STATEMENT_BODY_START_KW)).parse(i)?;
        let (i, body) = many0(preceded(multispace0, Self::parse_statement)).parse(i)?;
        let (rem, _end_kw) = preceded(multispace0, tag(IF_STATEMENT_END_KW)).parse(i)?;
        Ok((rem, Self::If { condition, body }))
    }

    pub fn parse_while_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        let (i, _whitespace) = multispace0.parse(input)?;
        let (i, condition) = preceded(
            tag(WHILE_STATEMENT_START_KW),
            delimited(space0, spanned(PExpr::parse_expr), space0),
        )
        .parse(i)?;
        let (i, _do_kw) = preceded(multispace0, tag(WHILE_STATEMENT_BODY_START_KW)).parse(i)?;
        let (i, body) = many0(preceded(multispace0, Self::parse_statement)).parse(i)?;
        let (rem, _end_kw) = preceded(multispace0, tag(WHILE_STATEMENT_END_KW)).parse(i)?;
        Ok((rem, Self::While { condition, body }))
    }

    pub fn parse_native_function_declaration(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "native-function-declaration",
            preceded(
                (tag(NATIVE_FUNCTION_KW), multispace1),
                Self::parse_function_decl_comps,
            ),
        )
        .map(|(identifier, generics, parameters, return_type)| {
            Self::Decl(Decl::NativeDecl(FunctionDeclaration {
                identifier,
                parameters,
                generics,
                return_type,
            }))
        })
        .parse(input)
    }

    pub fn parse_function_declaration(input: Input<'a>) -> B2PResult<'a, Self> {
        context("function-declaration", Self::parse_function_decl_comps)
            .map(|(identifier, generics, parameters, return_type)| {
                Self::new_fn_decl(identifier, parameters, generics, return_type)
            })
            .parse(input)
    }

    fn parse_generics(
        input: Input<'a>,
    ) -> B2PResult<'a, Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>> {
        context(
            "parse-generics",
            parse_poly_list_with(
                FUNCTION_GENERICS_START_KW,
                FUNCTION_GENERICS_DELIMITER_KW,
                FUNCTION_GENERICS_END_KW,
                (
                    spanned(parse_identifier),
                    opt(preceded(
                        (multispace0, tag(FUNCTION_GENERIC_SKILL_KW), multispace0),
                        separated_list0(
                            (multispace0, tag(FUNCTION_GENERIC_SKILL_SEP_KW), multispace0),
                            spanned(parse_identifier),
                        ),
                    ))
                    .map(|x| x.unwrap_or_default()),
                ),
            ),
        )
        .parse(input)
    }

    fn generic_names(generics: &[(Spanned<&'a str>, Vec<Spanned<&'a str>>)]) -> Vec<&'a str> {
        generics.iter().map(|(name, _)| name.node).collect()
    }

    fn bind_fun_decl_comps(comps: FunDeclComps<'a>, outer: &[&str]) -> FunDeclComps<'a> {
        let (identifier, generics, parameters, return_type) = comps;
        let mut names = Self::generic_names(&generics);
        names.extend_from_slice(outer);
        let parameters = parameters
            .into_iter()
            .map(|p| p.bind_generics(&names))
            .collect();
        let return_type = return_type.map(|r| r.bind_generics(&names));
        (identifier, generics, parameters, return_type)
    }

    fn parse_function_decl_comps(input: Input<'a>) -> B2PResult<'a, FunDeclComps<'a>> {
        Self::parse_unbound_function_decl_comps
            .map(|comps| Self::bind_fun_decl_comps(comps, &[]))
            .parse(input)
    }

    fn parse_unbound_function_decl_comps(input: Input<'a>) -> B2PResult<'a, FunDeclComps<'a>> {
        delimited(
            tag(FUNCTION_DECLARATION_KW).and(multispace0),
            (
                context("function-ident", spanned(parse_identifier)),
                opt(Self::parse_generics).map(|x| x.unwrap_or_default()),
                context(
                    "function-parameters",
                    parse_poly_list_with(
                        FUNCTION_PARAMETERS_START_KW,
                        FUNCTION_PARAMETERS_DELIMITER_KW,
                        FUNCTION_PARAMETERS_END_KW,
                        spanned(TypeParser::parse_type),
                    ),
                ),
                opt(preceded(
                    (multispace0, tag(":"), multispace0),
                    spanned(TypeParser::parse_type),
                )),
            ),
            tag(END_STMT_KW),
        )
        .parse(input)
    }

    pub fn parse_function_implementation(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "function-implementation",
            Self::parse_function_impl_components,
        )
        .map(|(identifier, parameters, body)| Self::new_fn_impl(identifier, parameters, body))
        .parse(input)
    }

    fn parse_function_impl_components(input: Input<'a>) -> B2PResult<'a, FunImplComps<'a>> {
        alt((
            context(
                "function-impl-body",
                delimited(
                    context("impl-kw", tag(FUNCTION_IMPLEMENTATION_KW)).and(multispace0),
                    (
                        context("function-identifier", spanned(parse_identifier)),
                        context(
                            "parameterers",
                            parse_poly_list_with(
                                FUNCTION_PARAMETERS_START_KW,
                                FUNCTION_PARAMETERS_DELIMITER_KW,
                                FUNCTION_PARAMETERS_END_KW,
                                parse_parameters,
                            ),
                        ),
                        preceded(
                            (
                                multispace0,
                                context("does-kw", tag(FUNCTION_IMPLEMENTATION_START_KW)),
                                multispace0,
                            ),
                            context("function-body", parse_statements),
                        ),
                    ),
                    (multispace0, tag(FUNCTION_BODY_END_KW)),
                ),
            ),
            context(
                "function-impl-single-stmt",
                preceded(
                    context("impl-kw", (tag(FUNCTION_IMPLEMENTATION_KW), multispace0)),
                    (
                        context("function-identifier", spanned(parse_identifier)),
                        context(
                            "parameterers",
                            parse_poly_list_with(
                                FUNCTION_PARAMETERS_START_KW,
                                FUNCTION_PARAMETERS_DELIMITER_KW,
                                FUNCTION_PARAMETERS_END_KW,
                                parse_parameters,
                            ),
                        ),
                        context(
                            "single-statement",
                            preceded(
                                multispace0,
                                alt((Self::parse_by_instinct, Self::parse_statement)),
                            ),
                        )
                        .map(|x| vec![x]),
                    ),
                ),
            ),
        ))
        .parse(input)
    }

    pub fn parse_block_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "block-statement",
            delimited(
                context(
                    "block-statement-start",
                    multispace0.and(tag(BLOCK_STATEMENT_START_KW).and(multispace0)),
                ),
                context("block-inner-statements", parse_statements),
                context(
                    "block-statement-end",
                    many0(alt((multispace1, parse_comments))).and(tag(BLOCK_STATEMENT_END_KW)),
                ),
            )
            .map(|body| Self::Block { body }),
        )
        .parse(input)
    }

    pub fn parse_function_invocation(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "function-invocation",
            delimited(
                tag(FUNCTION_INVOCATION_START_KW).and(multispace0),
                alt((PExpr::parse_method_call, PExpr::parse_function_call)),
                tag(FUNCTION_INVOCATION_END),
            ),
        )
        .map(|function| match function {
            PExpr::FunctionCall { ident, arguments } => {
                Self::FunctionInvocation { ident, arguments }
            }
            PExpr::MethodCall {
                ident,
                arguments,
                receiver,
                skill,
            } => Self::MethodInvocation {
                ident,
                arguments,
                receiver: *receiver,
                skill,
            },
            _ => unreachable!("only calls are parsed here"),
        })
        .parse(input)
    }

    pub fn parse_struct_declaration(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "structure-declaration",
            (
                context(
                    "structure-identifier",
                    preceded(
                        tag(STRUCT_KW),
                        preceded(
                            multispace0,
                            (
                                spanned(parse_identifier),
                                opt(Self::parse_generics).map(|x| x.unwrap_or_default()),
                            ),
                        ),
                    ),
                ),
                terminated(
                    context(
                        "structure-body",
                        preceded(
                            (multispace0, tag(STRUCT_DECL_KW)),
                            many0(preceded(multispace0, Self::parse_struct_field_statement)),
                        ),
                    ),
                    context(
                        "structure-end-kw",
                        preceded(multispace0, tag(STRUCT_END_KW)),
                    ),
                ),
            ),
        )
        .map(|((identifier, generics), fields)| {
            let names = Self::generic_names(&generics);
            let fields = fields
                .into_iter()
                .map(|(field, ty)| (field, ty.bind_generics(&names)))
                .collect();
            Self::new_struct_decl(identifier, generics, fields)
        })
        .parse(input)
    }

    pub fn parse_struct_field_statement(
        input: Input<'a>,
    ) -> B2PResult<'a, (Spanned<&'a str>, Spanned<Type<'a>>)> {
        pair(
            pair(
                preceded(
                    tag(STRUCT_FIELD_DECL_KW),
                    preceded(space0, spanned(parse_identifier)),
                ),
                preceded(
                    space0,
                    preceded(tag(":"), preceded(space0, spanned(TypeParser::parse_type))),
                ),
            ),
            tag(";"),
        )
        .map(|(f, _)| f)
        .parse(input)
    }

    pub fn parse_type_alias(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "type-alias-statement",
            terminated(
                pair(
                    delimited(
                        context(
                            "type-alias-kw-and-multispace",
                            preceded(tag(TYPE_ALIAS_KW), multispace0),
                        ),
                        (
                            context("type-alias-identifier", spanned(parse_identifier)),
                            context(
                                "generics",
                                opt(Self::parse_generics).map(|x| x.unwrap_or_default()),
                            ),
                        ),
                        context("type-alias-type", preceded(multispace0, tag(ASSIGNMENT_KW))),
                    ),
                    preceded(multispace0, spanned(TypeParser::parse_type)),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map(|((identifier, generics), b2_type)| {
            let b2_type = b2_type.bind_generics(&Self::generic_names(&generics));
            Self::new_type_alias(identifier, generics, b2_type)
        })
        .parse(input)
    }

    pub fn parse_import_module(input: Input<'a>) -> B2PResult<'a, Self> {
        context("import-module-statement", Self::parse_import)
            .map(Self::Import)
            .parse(input)
    }

    pub fn parse_import(input: Input<'a>) -> B2PResult<'a, Import<'a>> {
        context(
            "import",
            alt((
                Self::parse_import_partial,
                Self::parse_import_greedy,
                Self::parse_import_total,
            )),
        )
        .parse(input)
    }

    fn parse_import_head(input: Input<'a>) -> B2PResult<'a, Spanned<&'a str>> {
        preceded(
            (
                tag(IMPORT_MODULE_KW),
                multispace1,
                tag(IMPORT_MODULE_SND_KW),
                multispace1,
            ),
            spanned(parse_qualified_identifier),
        )
        .parse(input)
    }

    pub fn parse_import_total(input: Input<'a>) -> B2PResult<'a, Import<'a>> {
        context(
            "import-module-total",
            terminated(
                (
                    Self::parse_import_head,
                    opt(preceded(
                        (
                            multispace1,
                            tag(IMPORT_RENAME_KW),
                            multispace1,
                            tag(IMPORT_RENAME_SND_KW),
                            multispace1,
                        ),
                        spanned(parse_identifier),
                    )),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map(|(module, rename)| Import::Total { module, rename })
        .parse(input)
    }

    pub fn parse_import_greedy(input: Input<'a>) -> B2PResult<'a, Import<'a>> {
        context(
            "import-module-greedy",
            terminated(
                (
                    Self::parse_import_head,
                    preceded(multispace1, tag(IMPORT_GREEDY_KW)),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map(|(module, _)| Import::Greedy { module })
        .parse(input)
    }

    pub fn parse_import_partial(input: Input<'a>) -> B2PResult<'a, Import<'a>> {
        context(
            "import-module-partial",
            terminated(
                (
                    Self::parse_import_head,
                    preceded(
                        (multispace1, tag(IMPORT_BLOCK_START_KW), multispace1),
                        many0(terminated(Self::parse_import_item, multispace0)),
                    ),
                ),
                tag(IMPORT_BLOCK_END_KW),
            ),
        )
        .map(|(module, items)| Import::Partial { module, items })
        .parse(input)
    }

    pub fn parse_import_item(input: Input<'a>) -> B2PResult<'a, ImportItem<'a>> {
        context(
            "import-item",
            alt((
                Self::parse_import_take,
                Self::parse_import_disguise,
                Self::parse_nested_import,
            )),
        )
        .parse(input)
    }

    pub fn parse_nested_import(input: Input<'a>) -> B2PResult<'a, ImportItem<'a>> {
        context("nested-import", Self::parse_import)
            .map(ImportItem::Nested)
            .parse(input)
    }

    pub fn parse_import_kind(input: Input<'a>) -> B2PResult<'a, ImportKind> {
        context(
            "import-kind",
            alt((
                tag(IMPORT_KIND_VARIABLE_KW).map(|_| ImportKind::Variable),
                tag(IMPORT_KIND_FUNCTION_KW).map(|_| ImportKind::Function),
                tag(IMPORT_KIND_TYPE_KW).map(|_| ImportKind::Type),
                tag(IMPORT_KIND_SKILL_KW).map(|_| ImportKind::Skill),
                tag(IMPORT_KIND_MODULE_KW).map(|_| ImportKind::Module),
            )),
        )
        .parse(input)
    }

    pub fn parse_import_take(input: Input<'a>) -> B2PResult<'a, ImportItem<'a>> {
        context(
            "import-take",
            delimited(
                (tag(IMPORT_TAKE_KW), multispace1),
                (
                    Self::parse_import_kind,
                    preceded(multispace1, spanned(parse_identifier)),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map(|(kind, name)| ImportItem::Item {
            kind,
            name,
            rename: None,
        })
        .parse(input)
    }

    pub fn parse_import_disguise(input: Input<'a>) -> B2PResult<'a, ImportItem<'a>> {
        context(
            "import-disguise",
            delimited(
                (tag(IMPORT_DISGUISE_KW), multispace1),
                (
                    Self::parse_import_kind,
                    preceded(multispace1, spanned(parse_identifier)),
                    preceded(
                        (multispace1, tag(IMPORT_DISGUISE_TO_KW), multispace1),
                        spanned(parse_identifier),
                    ),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map(|(kind, name, rename)| ImportItem::Item {
            kind,
            name,
            rename: Some(rename),
        })
        .parse(input)
    }

    pub fn parse_export_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        context("export-statement", Self::parse_export)
            .map(Self::Export)
            .parse(input)
    }

    pub fn parse_export(input: Input<'a>) -> B2PResult<'a, Export<'a>> {
        context(
            "export",
            delimited(
                (
                    tag(EXPORT_KW),
                    multispace1,
                    tag(IMPORT_BLOCK_START_KW),
                    multispace1,
                ),
                many0(terminated(Self::parse_export_item, multispace0)),
                tag(IMPORT_BLOCK_END_KW),
            ),
        )
        .map(|items| Export { items })
        .parse(input)
    }

    pub fn parse_export_item(input: Input<'a>) -> B2PResult<'a, ExportItem<'a>> {
        context(
            "export-item",
            delimited(
                (tag(EXPORT_GIVE_KW), multispace1),
                (
                    Self::parse_import_kind,
                    preceded(multispace1, spanned(parse_qualified_identifier)),
                ),
                tag(END_STMT_KW),
            ),
        )
        .map_opt(|(kind, name)| {
            let last = name.node.rsplit(MODULE_PATH_KW).next()?;
            match (kind, last == name.node) {
                (ImportKind::Module, _) | (_, true) => Some(ExportItem {
                    kind,
                    name: Spanned::new(name.span, last),
                }),
                _ => None,
            }
        })
        .parse(input)
    }

    pub fn parse_tuple_unpacking(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "tuple-unpacking",
            delimited(
                (tag(VARIABLE_DECLARATION_KW), multispace0),
                (
                    parse_poly_list_with(
                        TUPLE_START_KW,
                        TUPLE_DELIMITER_KW,
                        TUPLE_END_KW,
                        spanned(parse_identifier),
                    ),
                    (multispace0, tag(UNPACK_KW), multispace0),
                    spanned(PExpr::parse_expr),
                ),
                (multispace0, tag(END_STMT_KW)),
            ),
        )
        .map(|(identifiers, _, value)| Self::new_tuple_unpack(identifiers, value))
        .parse(input)
    }

    pub fn parse_list_unpacking(input: Input<'a>) -> B2PResult<'a, Self> {
        let (rem, (idents, _, value)) = context(
            "list-unpacking",
            delimited(
                (tag(VARIABLE_DECLARATION_KW), multispace0),
                (
                    parse_poly_list_with(
                        LIST_START_KW,
                        LIST_DELIMITER_KW,
                        LIST_END_KW,
                        alt((
                            spanned(parse_identifier).map(|i| Ok(i)),
                            preceded(tag(LIST_UNPACKING_KW), spanned(parse_identifier))
                                .map(|i| Err(i)),
                        )),
                    ),
                    (multispace0, tag(UNPACK_KW), multispace0),
                    spanned(PExpr::parse_expr),
                ),
                (multispace0, tag(END_STMT_KW)),
            ),
        )
        .parse(input)?;

        let mut remainders = idents
            .iter()
            .filter_map(|i| i.clone().err())
            .collect::<Vec<_>>();
        if remainders.len() >= 2 {
            return Err(nom::Err::Error(B2PError::from_error_kind(
                input,
                ErrorKind::Fail,
            )));
        }
        let remainder = remainders.pop();
        Ok((
            rem,
            Self::new_list_unpack(
                idents.into_iter().filter_map(|i| i.ok()).collect(),
                remainder,
                value,
            ),
        ))
    }

    pub fn parse_struct_unpacking(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "struct-unpacking",
            delimited(
                (tag(VARIABLE_DECLARATION_KW), multispace0),
                (
                    parse_poly_list_with(
                        LIST_START_KW,
                        LIST_DELIMITER_KW,
                        LIST_END_KW,
                        (
                            terminated(opt(spanned(parse_identifier)), tag(STRUCT_FIELD_ACCESS_KW)),
                            spanned(parse_identifier),
                        ),
                    ),
                    (multispace0, tag(UNPACK_KW), multispace0),
                    spanned(PExpr::parse_expr),
                ),
                (multispace0, tag(END_STMT_KW)),
            ),
        )
        .map(|(identifiers, _, value)| Self::new_struct_unpack(identifiers, value))
        .parse(input)
    }

    pub fn parse_for_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "for",
            terminated(
                (
                    delimited(
                        (tag(FOR_START_KW), multispace0),
                        delimited(
                            (tag(FOR_CONDITION_START_KW), multispace0),
                            (
                                Self::_parse_variable_declaration_assignment,
                                delimited(
                                    multispace0,
                                    spanned(PExpr::parse_expr),
                                    tag(END_STMT_KW),
                                ),
                                // TODO: REASISGMNENT
                                preceded(multispace0, Self::_parse_variable_reassignment),
                            ),
                            (multispace0, tag(FOR_CONDITION_END_KW)),
                        ),
                        (multispace0, tag(FOR_BODY_START_KW)),
                    ),
                    parse_statements,
                ),
                (multispace0, tag(FOR_END_KW)),
            ),
        )
        .map(|((start_stmt, condition, incrementer), body)| Self::For {
            start_stmt,
            condition,
            incrementer,
            body,
        })
        .parse(input)
    }

    pub fn parse_list_reassignment(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "list-reassignment",
            (
                context("indexee", spanned(parse_identifier)),
                context(
                    "indices",
                    many1(delimited(
                        (multispace0, tag(LIST_START_KW), multispace0),
                        spanned(PExpr::parse_expr),
                        (multispace0, tag(LIST_END_KW)),
                    )),
                ),
                context(
                    "reassignment",
                    delimited(
                        multispace0,
                        opt(spanned(BinOp::parse_symbol)),
                        tag(ASSIGNMENT_KW),
                    ),
                ),
                context(
                    "new_value",
                    delimited(multispace0, spanned(PExpr::parse_expr), tag(END_STMT_KW)),
                ),
            ),
        )
        .map(
            |(ident, indices, reassignment, new_value)| Self::ListReassignment {
                ident,
                indices,
                reassignment,
                new_value,
            },
        )
        .parse(input)
    }

    pub fn parse_enum_declaration(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "enum-declaration",
            delimited(
                (tag(ENUM_START_KW), multispace0),
                (
                    spanned(parse_identifier),
                    opt(Self::parse_generics).map(|x| x.unwrap_or_default()),
                    preceded(
                        multispace0,
                        many0(preceded(
                            multispace0,
                            terminated(
                                (
                                    spanned(parse_identifier),
                                    opt(parse_poly_list_with(
                                        FUNCTION_PARAMETERS_START_KW,
                                        FUNCTION_PARAMETERS_DELIMITER_KW,
                                        FUNCTION_PARAMETERS_END_KW,
                                        spanned(TypeParser::parse_type),
                                    ))
                                    .map(|x| x.unwrap_or_default()),
                                ),
                                tag(END_STMT_KW),
                            ),
                        )),
                    ),
                ),
                (multispace0, tag(ENUM_END_KW)),
            ),
        )
        .map(|(identifier, generics, enumerations)| {
            let names = Self::generic_names(&generics);
            let enumerations = enumerations
                .into_iter()
                .map(|(variant, payloads)| {
                    let payloads = payloads
                        .into_iter()
                        .map(|p| p.bind_generics(&names))
                        .collect();
                    (variant, payloads)
                })
                .collect();
            Self::new_enum_decl(identifier, generics, enumerations)
        })
        .parse(input)
    }

    pub fn parse_when_statement(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "when-statement",
            delimited(
                (tag(WHEN_STATEMENT_START_KW), multispace0),
                (
                    terminated(
                        spanned(PExpr::parse_expr),
                        (multispace0, tag(WHEN_STATEMENT_BODY_START_KW), multispace0),
                    ),
                    many0(delimited(multispace0, WhenMatch::parse, multispace0)),
                ),
                (multispace0, tag(WHEN_STATEMENT_BODY_END_KW)),
            ),
        )
        .map(|(expr, branches)| Self::WhenStatement { expr, branches })
        .parse(input)
    }

    fn parse_bounded_component(
        input: Input<'a>,
    ) -> B2PResult<'a, (Spanned<Type<'a>>, Option<Spanned<&'a str>>)> {
        (
            spanned(TypeParser::parse_type),
            opt(preceded(
                (multispace1, tag(FUNCTION_GENERIC_SKILL_KW), multispace1),
                spanned(parse_identifier),
            )),
        )
            .parse(input)
    }

    fn parse_impl_head(
        input: Input<'a>,
    ) -> B2PResult<'a, (Spanned<Type<'a>>, Vec<Option<Spanned<&'a str>>>)> {
        alt((
            spanned((
                tag(LIST_START_KW),
                space0,
                spanned(TypeParser::parse_type),
                (multispace1, tag(FUNCTION_GENERIC_SKILL_KW), multispace1),
                spanned(parse_identifier),
                space0,
                tag(LIST_END_KW),
            ))
            .map(|Spanned { span, node }| {
                let (_, _, elem, _, bound, _, _) = node;
                (Spanned::new(span, Type::list(elem)), vec![Some(bound)])
            }),
            spanned(
                verify(
                    (
                        preceded(
                            (tag(TUPLE_START_KW), multispace0),
                            Self::parse_bounded_component,
                        ),
                        preceded(
                            (multispace0, tag(TUPLE_DELIMITER_KW), multispace0),
                            terminated(
                                Self::parse_bounded_component,
                                (multispace0, tag(TUPLE_END_KW)),
                            ),
                        ),
                    ),
                    |((_, fst), (_, snd))| fst.is_some() || snd.is_some(),
                ),
            )
            .map(|Spanned { span, node: ((fst, fb), (snd, sb)) }| {
                (Spanned::new(span, Type::tuple(fst, snd)), vec![fb, sb])
            }),
            spanned(TypeParser::parse_type).map(|ty| (ty, vec![])),
        ))
        .parse(input)
    }

    pub fn parse_skill_impl(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "trait-impl",
            terminated(
                (
                    context(
                        "type-identifier",
                        preceded(
                            not(terminated(
                                tag(SKILL_IMPL_BODY_END_KW),
                                not(peek(alphanumeric1)),
                            )),
                            terminated(
                                Self::parse_impl_head,
                                (multispace0, tag(SKILL_IMPL_KW), multispace0),
                            ),
                        ),
                    ),
                    context(
                        "skill",
                        (
                            spanned(parse_identifier),
                            opt(parse_poly_list_with(
                                FUNCTION_GENERICS_START_KW,
                                FUNCTION_GENERICS_DELIMITER_KW,
                                FUNCTION_GENERICS_END_KW,
                                spanned(TypeParser::parse_type),
                            ))
                            .map(|x| x.unwrap_or_default()),
                        ),
                    ),
                    context(
                        "body",
                        preceded(
                            (multispace0, tag(SKILL_IMPL_BODY_START_KW)),
                            parse_statements,
                        ),
                    ),
                ),
                context(
                    "trait-impl-end-kw",
                    (multispace0, tag(SKILL_IMPL_BODY_END_KW)),
                ),
            ),
        )
        .map(|((type_identifier, bounds), (skill, skill_generics), body)| {
            Self::new_trait_impl(type_identifier, bounds, skill, skill_generics, body)
        })
        .parse(input)
    }

    pub fn parse_skill_decl(input: Input<'a>) -> B2PResult<'a, Self> {
        context(
            "trait-decl",
            delimited(
                (tag(SKILL_DECL_KW), multispace0),
                (
                    terminated(
                        (
                            spanned(parse_identifier),
                            opt(Self::parse_generics).map(|x| x.unwrap_or_default()),
                            opt(preceded(
                                (multispace0, tag(SKILL_PREREQUISITE_KW), multispace0),
                                separated_list1(
                                    (multispace0, tag(SKILL_PREREQUISITE_SEP_KW), multispace0),
                                    spanned(parse_identifier),
                                ),
                            ))
                            .map(|x| x.unwrap_or_default()),
                        ),
                        (multispace0, tag(SKILL_DECL_BODY_START_KW), multispace0),
                    ),
                    many0(preceded(
                        multispace0,
                        alt((
                            Self::parse_function_impl_components.map(|o| Ok(o)),
                            Self::parse_unbound_function_decl_comps.map(|o| Err(o)),
                        )),
                    )),
                ),
                (multispace0, tag(SKILL_DECL_BODY_END_KW)),
            ),
        )
        .map(|((skill, generics, prerequisites), impls_decls)| {
            let outer = Self::generic_names(&generics);
            let mut decls = Vec::new();
            let mut impls = Vec::new();
            for id in impls_decls {
                match id {
                    Ok(i) => impls.push(i),
                    Err(d) => decls.push(Self::bind_fun_decl_comps(d, &outer)),
                }
            }
            Self::new_trait_decl(skill, generics, prerequisites, decls, impls)
        })
        .parse(input)
    }
}

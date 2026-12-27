use crate::{
    common::{B2Op, binop::BinOp, postfix::Postfix, primitive::Primitive},
    pexpr::PExpr,
    pstmt::{
        PStmt,
        decls::{
            Decl,
            variants::{
                EnumDeclaration, ListUnpacking, StructUnpacking, TypeAlias,
                VariableDeclarationAssignment,
            },
        },
        impls::Impl,
        when_match::WhenMatch,
    },
    utils::{Input, convert_error},
};
use common::types::{MonoType, PolyType, Type};
use p_macros::{
    b2, create_return_type, hashmap, lbop, leel, lfin, lfne, lg, lprt, ltype, lv, lvda, lvdar, lyg,
    rt,
};
use rstest::rstest;

#[rstest]
fn test_variable_declaration() {
    let input = r##"LET FOO: NIL;"##;
    let input = Input::new(input);
    let result = PStmt::parse_variable_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(
        result.unwrap().1,
        PStmt::new_var_decl("FOO".into(), ltype!(NIL).into(),)
    );
}

#[rstest]
fn test_variable_declaration_fails_with_missing_end_stmt_kw() {
    let input = r##"LET FOO"##;
    let result = PStmt::parse_variable_declaration(Input::new(input));
    assert!(result.is_err(), "{result:?}");
}

#[rstest]
#[case(
    r##"LET FOO = "BAR";"##,
    b2!(LET FOO = "BAR";)
)]
#[case(
    r##"
    LET me = STRUCTURE Person WITH
        IMPL firstName = "Nils";
        IMPL lastName = "Fitjar";
        IMPL age = 24;
    END;
    "##,
    b2!(LET me = b2!(
        STRUCTURE Person WITH
            IMPL firstName = "Nils";
            IMPL lastName = "Fitjar";
            IMPL age = 24;
        END
    );)
)]
fn test_variable_declaration_assignment(#[case] input: &str, #[case] expected: PStmt) {
    let result = PStmt::parse_variable_declaration_assignment(Input::new(input));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
fn test_variable_declaration_assignment_fails_with_missing_end_stmt_kw() {
    let input = r##"LET FOO = "BAR""##;
    let result = PStmt::parse_variable_declaration_assignment(Input::new(input));
    assert!(result.is_err(), "{result:?}");
}

#[rstest]
fn test_variable_declaration_assignment_consumes_end_stmt_kw() {
    let input = r##"LET FOO = "BAR";"##;
    let result = PStmt::parse_variable_declaration_assignment(Input::new(input));
    assert!(result.is_ok(), "{result:?}");
    assert_ne!(result.unwrap().0.to_string(), ";");
}

#[rstest]
#[case(
    r##"FOO = "BAR";"##,
    PStmt::VariableReassignment {
        ident: "FOO".into(),
        new_value: PExpr::Literal(Primitive::Str("BAR".into())).into(),
        reassignment: None
    }
)]
#[case(
    r##"
    hello += ", World!";
    "##,
    PStmt::VariableReassignment {
        ident: "hello".into(),
        new_value: PExpr::Literal(Primitive::Str(", World!".into())).into(),
        reassignment: Some(BinOp::Add.into()),
    }
)]
fn test_variable_reassignment(#[case] input: &str, #[case] expected: PStmt) {
    let result = PStmt::parse_variable_reassignment(Input::new(input));
    assert!(result.is_ok(), "{:?}", result.unwrap_err());
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
fn test_variable_reassignment_addition() {
    let input = r##"FOO += "BAR";"##;
    let result = PStmt::parse_variable_reassignment(Input::new(input));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        result.unwrap().1,
        PStmt::VariableReassignment {
            ident: "FOO".into(),
            new_value: PExpr::Literal(Primitive::Str("BAR".into())).into(),
            reassignment: Some(BinOp::Add.into())
        }
    );
}

#[rstest]
fn test_variable_reassignment_fails_with_missing_end_stmt_kw() {
    let input = r##"FOO = "BAR""##;
    let result = PStmt::parse_variable_reassignment(Input::new(input));
    assert!(result.is_err(), "{result:?}");
}

#[rstest]
#[case(
    r##"
        IF TRUE THEN
        FI
    "##,
    PStmt::If { condition: PExpr::Literal(Primitive::Bool(true)).into(), body: Vec::new() }
)]
#[case(
    r##"
        IF FALSE THEN
        FI
    "##,
    PStmt::If { condition: PExpr::Literal(Primitive::Bool(false)).into(), body: Vec::new() }
)]
#[case(
    r##"
        IF TRUE THEN
            LET FOO = "BAR";
        FI
    "##,
    PStmt::If {
        condition: PExpr::Literal(Primitive::Bool(true)).into(),
        body: vec![
            b2!(LET FOO = "BAR";)
        ]
    }
)]
#[case::nested_if_statement(
    r##"
        IF TRUE THEN
            LET FOO = "BAR";
            IF TRUE THEN
                LET BAR = "FOO";
            FI
        FI
    "##,
    PStmt::If {
        condition: PExpr::Literal(Primitive::Bool(true)).into(),
        body: vec![
            b2!(LET FOO = "BAR";),
            PStmt::If {
                condition: PExpr::Literal(Primitive::Bool(true)).into(),
                body: vec![
                    b2!(LET BAR = "FOO";),
                ]
            }
        ]
    }
)]
fn test_parse_if(#[case] input: &str, #[case] expected: PStmt) {
    let result = PStmt::parse_if_statement(Input::new(input));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"
        WHILE TRUE DO
        END
    "##,
    PStmt::While { condition: PExpr::Literal(Primitive::Bool(true)).into(), body: Vec::new() }
)]
#[case(
    r##"
        WHILE FALSE DO
        END
    "##,
    PStmt::While { condition: PExpr::Literal(Primitive::Bool(false)).into(), body: Vec::new() }
)]
#[case(
    r##"
        WHILE TRUE DO
            LET FOO = "BAR";
        END
    "##,
    PStmt::While {
        condition: PExpr::Literal(Primitive::Bool(true)).into(),
        body: vec![
            b2!(LET FOO = "BAR";)
        ]
    }
)]
#[case(
    r##"
    WHILE (TRUE) DO
        INVOKE PRINT("Hello!");
        BREAK;
    END
    "##,
    PStmt::While {
        condition: PExpr::Group(Box::new(PExpr::Literal(Primitive::Bool(true)).into())).into(),
        body: vec![
            PStmt::FunctionInvocation {
                ident: "PRINT".into(),
                arguments: vec![PExpr::Literal(Primitive::Str("Hello!".into())).into()]
            },
            PStmt::Break,
        ]
    }
)]
#[case(
    r##"WHILE ((p * p) <= n) DO
        END
    "##,
    PStmt::While {
        condition: lg!(lbop!(lg!(lbop!(lv!("p"), BinOp::Mul, lv!("p"))), BinOp::Leq, lv!("n"))).into(),
        body: Vec::new(),
    }
)]
fn test_parse_while(#[case] input: &str, #[case] expected: PStmt) {
    let result = PStmt::parse_while_statement(Input::new(input));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"DECL f();
    "##,
    b2!(DECL f();)
)]
#[case(
    r##"DECL foo() : INT;
    "##,
    b2!(DECL foo() : INT;)
)]
#[case(
    r##"DECL
        bar(INT, INT, INT);
    "##,
    b2!(DECL bar(INT, INT, INT);)
)]
#[case(
    r##"DECL foobar(INT, INT, INT, STR) : STR;
    "##,
    b2!(DECL foobar(INT, INT, INT, STR) : STR;)
)]
#[case(
    "DECL map([INT], {INT => INT}): [INT];",
    b2!(DECL map(ltype!([INT]), ltype!(INT => INT)) : ltype!([INT]);)
)]
fn test_parse_function_declaration(#[case] input: &str, #[case] expected: PStmt) {
    let input = Input::new(input);
    let result = PStmt::parse_function_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"IMPL f() DOES END
    "##,
    PStmt::Impl(Impl::new_fn("f".into(), Vec::new(), Vec::new(),))
)]
#[case(
    r##"IMPL f() DOES
        END
    "##,
    PStmt::Impl(Impl::new_fn("f".into(), Vec::new(), Vec::new(),))
)]
#[case(
    r##"IMPL foo() DOES
            LET BAR = 0;
        END
    "##,
    PStmt::Impl(Impl::new_fn(
        "foo".into(),
        Vec::new(),
        vec![b2!(LET BAR = 0;)],
    ))
)]
#[case(
    r##"IMPL bar(a, b, c) DOES
        END
    "##,
    PStmt::Impl(Impl::new_fn(
        "bar".into(),
        vec![("a".into(), None), ("b".into(), None), ("c".into(), None)],
        Vec::new(),
    ))
)]
#[case(
    r##"IMPL foobar(a = "FOO") DOES
            LET BAR = 0;
        END
    "##,
    PStmt::Impl(Impl::new_fn(
        "foobar".into(),
        vec![("a".into(), Some(PExpr::Literal(Primitive::Str("FOO".into())).into()))],
        vec![b2!(LET BAR = 0;)],
    ))
)]
#[case(
    r##"IMPL Person(firstName, lastName, age, city, postcode, street) DOES
        RETURN (firstName, (lastName, (age, (city, (postcode, (street, -1))))));
    END
    "##,
    PStmt::Impl(Impl::new_fn(
        "Person".into(),
        vec![
            ("firstName".into(), None),
            ("lastName".into(), None),
            ("age".into(), None),
            ("city".into(), None),
            ("postcode".into(), None),
            ("street".into(), None),
        ],
        vec![PStmt::Return {
            value: Some(PExpr::Tuple(
                Box::new(PExpr::Variable("firstName").into()),
                Box::new(PExpr::Tuple(
                    Box::new(PExpr::Variable("lastName").into()),
                    Box::new(PExpr::Tuple(
                        Box::new(PExpr::Variable("age").into()),
                        Box::new(PExpr::Tuple(
                            Box::new(PExpr::Variable("city").into()),
                            Box::new(PExpr::Tuple(
                                Box::new(PExpr::Variable("postcode").into()),
                                Box::new(PExpr::Tuple(
                                    Box::new(PExpr::Variable("street").into()),
                                    Box::new(PExpr::Literal(Primitive::Int(-1)).into())
                                ).into())
                            ).into())
                        ).into())
                    ).into())
                ).into())
            ).into())
        }]
    ))
)]
#[case::map_for_int(
    r##"IMPL map(xs, f) DOES
            WHEN xs THEN
                [] FOLLOWS
                    RETURN [];
                END
                [y, ...ys] FOLLOWS
                    RETURN APPEND(f(y), map(ys, f));
                END
            END
        END"##,
    PStmt::Impl(Impl::new_fn(
        "map".into(), 
        vec![("xs".into(), None), ("f".into(), None)],
        vec![
            PStmt::WhenStatement {
                expr: PExpr::Variable("xs".into()).into(),
                branches: vec![
                    (
                        WhenMatch::EmptyList { condition: None },
                        vec![rt!(leel!())]
                    ),
                    (
                        WhenMatch::VariadicList {
                            idents: vec!["y".into()],
                            remainder: Some("ys".into()),
                            condition: None
                        },
                        vec![rt!(lfne!("APPEND".into(), lfne!("f".into(), lv!("y")), lfne!("map".into(), lv!("ys"), lv!("f"))))]
                    )
                ]
            }
        ]
    ))
)]
fn test_parse_function_implementation(#[case] input: &str, #[case] expected: PStmt) {
    let input = Input::new(input);
    let result = PStmt::parse_function_implementation(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"IMPL FOOBAR() DOES
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
    END
    "##,
    PStmt::Impl(Impl::new_fn(
        "FOOBAR".into(),
        Vec::new(),
        vec![
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
        ]
    ))
)]
#[case(
    r##"
    IF TRUE THEN
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
        LET BAR = 0;
    FI
    "##,
    PStmt::If {
        condition: PExpr::Literal(Primitive::Bool(true)).into(),
        body: vec![
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
            b2!(LET BAR = 0;),
        ]
    }
)]
#[case(
    r##"
    DO END
    "##,
    PStmt::Block { body: Vec::new() }
)]
fn test_parse_multiline_statements(#[case] input: &str, #[case] expected: PStmt) {
    let input = Input::new(input);
    let result = PStmt::parse_statement(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"
    DO END
    "##,
    PStmt::Block { body: Vec::new() }
)]
#[case(
    r##"
    DO
    END
    "##,
    PStmt::Block { body: Vec::new() }
)]
#[case(
    r##"
    DO
        # COmments
    END
    "##,
    PStmt::Block { body: Vec::new() }
)]
#[case(
    r##"
    DO
        LET FOO: NIL;
    END
    "##,
    PStmt::Block { body: vec![b2!(LET FOO: NIL;).into()] }
)]
fn test_parse_block_statements(#[case] input: &str, #[case] expected: PStmt) {
    let input = Input::new(input);
    let result = PStmt::parse_block_statement(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"INVOKE PRINT("HELLO");"##,
    PStmt::FunctionInvocation {
        ident: "PRINT".into(),
        arguments: vec![PExpr::Literal(Primitive::Str("HELLO".into())).into()],
    }
)]
#[case(
    r##"INVOKE PRINT("Before: " + global);"##,
    PStmt::FunctionInvocation {
        ident: "PRINT".into(),
        arguments: vec![
            PExpr::Op(Box::new(B2Op::binary(
                PExpr::Literal(Primitive::Str("Before: ".into())),
                BinOp::Add,
                PExpr::Variable("global")
            ).into())).into()
        ],
    }
)]
#[case(
    r##"INVOKE PRINT("foo is empty");"##,
    lprt!("foo is empty")
)]
fn test_parse_function_invocation(#[case] input: &str, #[case] expected: PStmt) {
    let input = Input::new(input);
    let result = PStmt::parse_function_invocation(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"ALIAS Foo = INT;"##,
    b2!(ALIAS Foo = INT;)
)]
#[case(
    r##"ALIAS Foo = (INT, INT);"##,
    b2!(ALIAS Foo = ltype!((INT, INT));)
)]
#[case(
    r##"ALIAS Foo = (INT, (INT, INT));"##,
    b2!(ALIAS Foo = ltype!((INT, ltype!((INT, INT))));)
)]
#[case(
    r##"ALIAS Foo[T] = (INT, (INT, T));"##,
    PStmt::Decl(Decl::TypeDecl(TypeAlias::new("Foo".into(), vec![(common::spanned::Spanned::empty("T"), Vec::new())], ltype!((INT, ltype!((INT, lyg!("T"))))).into())))
)]
fn test_parse_type_alias(#[case] input: &str, #[case] expected: PStmt) {
    let input = Input::new(input);
    let result = PStmt::parse_type_alias(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case::alias(r##"ALIAS Foo = (INT, (INT, INT))"##)]
#[case::declare_variable(r##"LET foo"##)]
#[case::variable_assignment(r##"LET foo = "bar""##)]
#[case::variable_reassignment(r##"foo = "bar""##)]
#[case::variable_reassignment_add(r##"foo += "bar""##)]
#[case::import(r##"IMPORT MODULE Foobar"##)]
#[case::function_invocation(r##"INVOKE Foo()"##)]
fn test_parse_stmts_fail_with_missing_end_stmt_kw(#[case] input: &str) {
    let input = Input::new(input);
    let result = PStmt::parse_statement(input);
    assert!(
        result.is_err(),
        "Remainding: {}, result: {:?}",
        result.clone().unwrap().0,
        result.unwrap().1
    );
}

#[test]
fn test_return_with_nested_index() {
    const INPUT: &str = r##"RETURN p[1][1][0];"##;
    let input = Input::new(INPUT);
    let expected = PStmt::Return {
        value: Some(
            PExpr::Op(Box::new(
                B2Op::postfix(
                    PExpr::Op(Box::new(
                        B2Op::postfix(
                            PExpr::Op(Box::new(
                                B2Op::postfix(
                                    PExpr::Variable("p"),
                                    Postfix::Index(PExpr::Literal(Primitive::Int(1))),
                                )
                                .into(),
                            )),
                            Postfix::Index(PExpr::Literal(Primitive::Int(1))),
                        )
                        .into(),
                    )),
                    Postfix::Index(PExpr::Literal(Primitive::Int(0))),
                )
                .into(),
            ))
            .into(),
        ),
    };
    let result = PStmt::parse_return(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_function_impl_get_age() {
    const INPUT: &str = r##"IMPL getAge(p) DOES
                RETURN p[1][1][0];
            END"##;
    let input = Input::new(INPUT);
    let expected = PStmt::Impl(Impl::new_fn(
        "getAge".into(),
        vec![("p".into(), None)],
        vec![PStmt::Return {
            value: Some(
                PExpr::Op(Box::new(
                    B2Op::postfix(
                        PExpr::Op(Box::new(
                            B2Op::postfix(
                                PExpr::Op(Box::new(
                                    B2Op::postfix(
                                        PExpr::Variable("p"),
                                        Postfix::Index(PExpr::Literal(Primitive::Int(1))),
                                    )
                                    .into(),
                                )),
                                Postfix::Index(PExpr::Literal(Primitive::Int(1))),
                            )
                            .into(),
                        )),
                        Postfix::Index(PExpr::Literal(Primitive::Int(0))),
                    )
                    .into(),
                ))
                .into(),
            ),
        }],
    ));
    let result = PStmt::parse_function_implementation(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_function_unpacking() {
    const INPUT: &str = r##"LET (firstName, lastName, age, city, postCode, street) >< p;"##;
    let input = Input::new(INPUT);
    let expected = b2!(LET (firstName, lastName, age, city, postCode, street) >< p;);
    let result = PStmt::parse_tuple_unpacking(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_for_loop() {
    const INPUT: &str = r##"FOR (LET i = 2; i <= (n + 1); i = i + 1;) THEN
            END
        "##;
    let input = Input::new(INPUT);
    let expected = PStmt::For {
        start_stmt: lvdar!("i", 2),
        condition: lbop!(lv!("i"), BinOp::Leq, lg!(lbop!(lv!("n"), BinOp::Add, 1))).into(),
        incrementer: lvdar!("i", lbop!(lv!("i"), BinOp::Add, 1)),
        body: Vec::new(),
    };
    let result = PStmt::parse_for_statement(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_variable_declaration_assignment_with_type() {
    const INPUT: &str = r##"LET result: STR = "";"##;
    let input = Input::new(INPUT);
    let expected = b2!(LET result: ltype!(STR), "";);
    let result = PStmt::parse_variable_declaration_assignment(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_list_reasignment() {
    let input = Input::new(r##"prime[i] = FALSE;"##);
    let expected = PStmt::ListReassignment {
        ident: "prime".into(),
        indices: vec![lv!("i").into()],
        reassignment: None,
        new_value: PExpr::bool(false).into(),
    };
    let result = PStmt::parse_list_reassignment(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_nested_list_reasignment() {
    let input = Input::new(r##"grid[i][j] += 1;"##);
    let result = PStmt::parse_list_reassignment(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    match result.unwrap().1 {
        PStmt::ListReassignment {
            indices,
            reassignment,
            ..
        } => {
            assert_eq!(indices.len(), 2);
            assert!(reassignment.is_some());
        }
        other => panic!("unexpected statement: {other:?}"),
    }
}

#[test]
fn test_list_unpacking() {
    let input = Input::new(r##"LET [a, b, ...cd] >< list;"##);
    let expected = PStmt::Decl(Decl::LstUnpk(ListUnpacking {
        identifiers: vec!["a".into(), "b".into()],
        remainder: Some("cd".into()),
        value: lv!("list").into(),
    }));
    let result = PStmt::parse_list_unpacking(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_struct_unpacking() {
    let input = Input::new(r##"LET [::a, ::b] >< struct;"##);
    let expected = PStmt::Decl(Decl::StrUnpk(StructUnpacking {
        identifiers: vec![(None, "a".into()), (None, "b".into())],
        value: lv!(struct).into(),
    }));
    let result = PStmt::parse_struct_unpacking(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_when_branch_empty_list() {
    let input = Input::new(
        r##"[] FOLLOWS
                        INVOKE PRINT("foo is empty");
                    END
                "##,
    );
    let expected = (
        WhenMatch::EmptyList { condition: None },
        vec![lprt!("foo is empty")],
    );
    let result = WhenMatch::parse_empty_list(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_when_stmt() {
    let input = Input::new(
        r##"WHEN foo THEN
                        [] FOLLOWS
                            INVOKE PRINT("foo is empty");
                        END
                        [x] FOLLOWS
                            INVOKE PRINT("foo is a singleton with " + SHOW(x));
                        END
                        _ AND x == y FOLLOWS
                            INVOKE PRINT("foo");
                        END
                        _ FOLLOWS
                            INVOKE PRINT("");
                        END
                        [x, y, ...xs] FOLLOWS
                            INVOKE PRINT("");
                        END
                        [x, y, ...xs] AND x == y FOLLOWS
                        END
                    END
                "##,
    );
    let expected = PStmt::WhenStatement {
        expr: PExpr::Variable("foo".into()).into(),
        branches: vec![
            (
                WhenMatch::EmptyList { condition: None },
                vec![lprt!("foo is empty")],
            ),
            (
                WhenMatch::Singleton {
                    ident: "x".into(),
                    condition: None,
                },
                vec![lprt!(lbop!(
                    "foo is a singleton with ",
                    BinOp::Add,
                    lfne!("SHOW".into(), lv!("x"))
                ))],
            ),
            (
                WhenMatch::CatchAll {
                    ident: "_".into(),
                    condition: Some(lbop!(lv!("x"), BinOp::Eq, lv!("y")).into()),
                },
                vec![lprt!("foo")],
            ),
            (
                WhenMatch::CatchAll {
                    ident: "_".into(),
                    condition: None,
                },
                vec![lprt!("")],
            ),
            (
                WhenMatch::VariadicList {
                    idents: vec!["x".into(), "y".into()],
                    remainder: Some("xs".into()),
                    condition: None,
                },
                vec![lprt!((""))],
            ),
            (
                WhenMatch::VariadicList {
                    idents: vec!["x".into(), "y".into()],
                    remainder: Some("xs".into()),
                    condition: Some(lbop!(lv!("x"), BinOp::Eq, lv!("y")).into()),
                },
                vec![],
            ),
        ],
    };
    let result = PStmt::parse_when_statement(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[test]
fn test_variadic_list_branch() {
    let input = Input::new(
        r##"[x, y, ...xs] AND x == y FOLLOWS
                        INVOKE PRINT("");
                    END
                "##,
    );
    let expected = (
        WhenMatch::VariadicList {
            idents: vec!["x".into(), "y".into()],
            remainder: Some("xs".into()),
            condition: Some(lbop!(lv!("x"), BinOp::Eq, lv!("y")).into()),
        },
        vec![lprt!("")],
    );
    let result = WhenMatch::parse_variadic_list(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
#[case(
    r##"[] FOLLOWS
        INVOKE PRINT("foo is empty");
    END"##,
    (
        WhenMatch::EmptyList { condition: None },
        vec![lprt!("foo is empty")],
    )
)]
#[case(
    r##"[x] FOLLOWS
        INVOKE PRINT("foo is a singleton with " + SHOW(x));
    END"##,
    (
        WhenMatch::Singleton {
            ident: "x".into(),
            condition: None,
        },
        vec![lprt!(lbop!(
            "foo is a singleton with ",
            BinOp::Add,
            lfne!("SHOW".into(), lv!("x"))
        ))],
    )
)]
#[case(
    r##"[x, y, ...xs] AND x == y FOLLOWS
    END"##,
    (
        WhenMatch::VariadicList {
            idents: vec!["x".into(), "y".into()],
            remainder: Some("xs".into()),
            condition: Some(lbop!(lv!("x"), BinOp::Eq, lv!("y")).into()),
        },
        vec![],
    )
)]
#[case(
    r##"[x, y, ...xs] FOLLOWS
        INVOKE PRINT("");
    END"##,
    (
        WhenMatch::VariadicList {
            idents: vec!["x".into(), "y".into()],
            remainder: Some("xs".into()),
            condition: None,
        },
        vec![lprt!((""))],
    ),
)]
#[case(
    r##"_ FOLLOWS
        INVOKE PRINT("");
    END"##,
    (
        WhenMatch::CatchAll {
            ident: "_".into(),
            condition: None,
        },
        vec![lprt!("")],
    ),
)]
#[case(
    r##"_ AND x == y FOLLOWS
        INVOKE PRINT("");
    END"##,
    (
        WhenMatch::CatchAll {
            ident: "_".into(),
            condition: Some(lbop!(lv!("x"), BinOp::Eq, lv!("y")).into()),
        },
        vec![lprt!("")],
    ),
)]
#[case(
    r##"_ AND x == y FOLLOWS
    END"##,
    (
        WhenMatch::CatchAll {
            ident: "_".into(),
            condition: Some(lbop!(lv!("x"), BinOp::Eq, lv!("y")).into()),
        },
        vec![],
    ),
)]
fn test_parse_list_branch(#[case] input: &str, #[case] expected: (WhenMatch, Vec<PStmt>)) {
    let input = Input::new(input);
    let result = WhenMatch::parse(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(result.unwrap().1, expected);
}

#[rstest]
fn test_when_statement_example() {
    let input = Input::new(
        r##"WHEN foo THEN
            [] FOLLOWS
                INVOKE PRINT("foo is empty");
            END
            [x] FOLLOWS
                INVOKE PRINT("foo is a singleton with " + SHOW(x));
            END
            [x, y, ...xs] FOLLOWS
                INVOKE PRINT("foo contains atleast two elements, and " + SHOW(LENGTH(xs)) + " more elements");
            END
            [x, y, ...xs] AND x == y FOLLOWS
                INVOKE PRINT("foo contains atleast two elements, both of which are equal, and " + SHOW(LENGTH(xs)) + " more elements");
            END
            END
        "##,
    );
    let result = PStmt::parse_statement(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[test]
fn test_parse_enum() {
    let input = Input::new(
        r##"ENUMS Days
                    Monday;
                    Tuesday;
                    Wednsday;
                    Thursday;
                    Friday;
                    Saturday;
                    Sunday;
                END
                "##,
    );
    let result = PStmt::parse_enum_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[test]
fn test_parse_enum_with_types() {
    let input = Input::new(
        r##"ENUMS Days
                    Monday(INT);
                    Tuesday;
                    Wednsday;
                    Thursday;
                    Friday;
                    Saturday;
                    Sunday;
                END
                "##,
    );
    let result = PStmt::parse_enum_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[test]
fn test_parse_enum_with_generics() {
    let input = Input::new(
        r##"ENUMS Days[T]
                    Monday(T);
                    Tuesday;
                    Wednsday;
                    Thursday;
                    Friday;
                    Saturday;
                    Sunday;
                END
                "##,
    );
    let result = PStmt::parse_enum_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[test]
fn test_parse_struct_with_generics() {
    let input = Input::new(
        r##"STRUCTURE Days[T] WHERE
                    DECL foo: T;
                END
                "##,
    );
    let result = PStmt::parse_struct_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[test]
fn test_recursive_enum() {
    let input = Input::new(
        r##"ENUMS Days
                    Tuesday(IT);
                END
                "##,
    );
    let result = PStmt::parse_enum_declaration(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert_eq!(
        result.unwrap().1,
        PStmt::Decl(Decl::EnumDecl(EnumDeclaration::new(
            "Days".into(),
            Vec::new(),
            vec![("Tuesday".into(), vec![ltype!(IT).into()])]
        )))
    )
}

#[test]
fn skill_impl_on_a_list_type_after_another_impl() {
    use crate::{pmod::PModule, utils::Input};
    let body = "WITH\n  IMPL len(x) BY INSTINCT;\nEND\n";
    for first in ["INT", "STR"] {
        let src = format!(
            "BEGIN MODULE P\n{first} KNOWS LENGTH {body}\n[T] KNOWS LENGTH {body}\nMODULE P END\n"
        );
        let (_, module) = PModule::parse_program(Input::new(&src)).unwrap();
        assert_eq!(module.statements().len(), 2);
    }
}

#[test]
fn test_when_type_branch_is_not_a_catch_all() {
    let input = Input::new("IS INT FOLLOWS\n  INVOKE PRINT(\"int\");\nEND");
    let result = WhenMatch::parse(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert!(matches!(result.unwrap().1.0, WhenMatch::Type { .. }));
}

#[test]
fn test_when_nil_type_branch() {
    let input = Input::new("IS NIL FOLLOWS\n  INVOKE PRINT(\"nil\");\nEND");
    let result = WhenMatch::parse(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert!(matches!(result.unwrap().1.0, WhenMatch::Type { .. }));
}

#[test]
fn test_when_catch_all_starting_with_is_stays_a_catch_all() {
    let input = Input::new("ISOLATED FOLLOWS\n  INVOKE PRINT(\"x\");\nEND");
    let result = WhenMatch::parse(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    assert!(matches!(result.unwrap().1.0, WhenMatch::CatchAll { .. }));
}

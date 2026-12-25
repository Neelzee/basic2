use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const EQ: &str = "KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END";
const NEQ: &str = "KNOWS NOTEQUALITY WITH END";

#[test]
fn variants_without_payload_compare_by_name() {
    let out = run(prog(&format!(
        r#"ENUMS Days Monday; Tuesday; END
Days {EQ}
Days {NEQ}
LET d = Days.Monday;
INVOKE PRINT(d == Days.Monday);
INVOKE PRINT(d == Days.Tuesday);
INVOKE PRINT(d != Days.Tuesday);
INVOKE PRINT(Days.Tuesday != Days.Tuesday);"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE", "TRUE", "FALSE"]);
}

#[test]
fn payloads_are_compared_with_their_own_equality() {
    let out = run(prog(&format!(
        r#"ENUMS Opt Some(INT); Pair(STR, INT); Nothing; END
Opt {EQ}
INVOKE PRINT(Opt.Some(1) == Opt.Some(1));
INVOKE PRINT(Opt.Some(1) == Opt.Some(2));
INVOKE PRINT(Opt.Some(1) == Opt.Nothing);
INVOKE PRINT(Opt.Nothing == Opt.Nothing);
INVOKE PRINT(Opt.Pair("a", 1) == Opt.Pair("a", 1));
INVOKE PRINT(Opt.Pair("a", 1) == Opt.Pair("b", 1));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE", "FALSE", "TRUE", "TRUE", "FALSE"]);
}

#[test]
fn payload_that_is_an_enum_needs_that_enums_equality() {
    let decls = "ENUMS A X; Y; END\nENUMS B Wrap(A); END";
    // A does not know EQUALITY yet
    let err = run(prog(&format!("{decls}\nB {EQ}"))).unwrap_err();
    assert!(err.contains("InstinctPayloadMissingSkill"), "{err}");

    let out = run(prog(&format!(
        r#"{decls}
A {EQ}
B {EQ}
INVOKE PRINT(B.Wrap(A.X) == B.Wrap(A.X));
INVOKE PRINT(B.Wrap(A.X) == B.Wrap(A.Y));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE"]);
}

#[test]
fn payload_with_custom_equality_is_respected() {
    // A's equality is written by hand and says every A is equal to every other A
    let out = run(prog(&format!(
        r#"ENUMS A X; Y; END
A KNOWS EQUALITY WITH
  IMPL equality(a, b) RETURN TRUE;
END
ENUMS B Wrap(A); END
B {EQ}
INVOKE PRINT(B.Wrap(A.X) == B.Wrap(A.Y));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
}

#[test]
fn generic_enum_payload_is_rejected() {
    let err = run(prog(&format!(
        "ENUMS Opt[T] Some(T); Nothing; END\nOpt {EQ}"
    )))
    .unwrap_err();
    assert!(err.contains("InstinctPayloadMissingSkill"), "{err}");
}

#[test]
fn recursive_enum() {
    let out = run(prog(&format!(
        r#"ENUMS Tree Leaf(INT); Node(IT, IT); END
Tree {EQ}
INVOKE PRINT(Tree.Node(Tree.Leaf(1), Tree.Leaf(2)) == Tree.Node(Tree.Leaf(1), Tree.Leaf(2)));
INVOKE PRINT(Tree.Node(Tree.Leaf(1), Tree.Leaf(2)) == Tree.Node(Tree.Leaf(1), Tree.Leaf(3)));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE"]);
}

#[test]
fn equality_is_opt_in() {
    let err = run(prog(
        "ENUMS Days Monday; END\nINVOKE PRINT(Days.Monday == Days.Monday);",
    ))
    .unwrap_err();
    assert!(err.contains("TraitErrMissingDeclaration"), "{err}");
}

#[test]
fn unknown_variant_is_rejected() {
    let err = run(prog("ENUMS Days Monday; END\nLET d = Days.Nope;")).unwrap_err();
    assert!(err.contains("UnknownEnumVariant"), "{err}");
    assert!(err.contains("Nope"), "{err}");
}

#[test]
fn unknown_enum_is_rejected() {
    let err = run(prog("LET d = Nope.Monday;")).unwrap_err();
    assert!(err.contains("UnknownEnum"), "{err}");
    assert!(err.contains("Nope"), "{err}");
}

#[test]
fn payload_count_must_match_the_declaration() {
    let decls = "ENUMS Option[T] Some(T); Pair(T, T); Nothing; END";
    for (value, expected, got) in [
        ("Option.Some(1, 2)", 1, 2),
        ("Option.Some", 1, 0),
        ("Option.Pair(1)", 2, 1),
        ("Option.Nothing(1)", 0, 1),
    ] {
        let err = run(prog(&format!("{decls}\nLET v = {value};"))).unwrap_err();
        assert!(err.contains("EnumVariantArity"), "{value}: {err}");
        assert!(
            err.contains(&format!("expected: {expected}")),
            "{value}: {err}"
        );
        assert!(err.contains(&format!("got: {got}")), "{value}: {err}");
    }
}

#[test]
fn valid_constructions_are_accepted() {
    let out = run(prog(
        r#"ENUMS Option[T] Some(T); Pair(T, T); Nothing; END
LET a = Option.Some(1);
LET b = Option.Pair(1, 2);
LET c = Option.Nothing;
INVOKE PRINT("ok");"#,
    ))
    .unwrap();
    assert_eq!(out, ["ok"]);
}

const OPTION: &str = "ENUMS Option[T] Some(T); Nothing; END";
const BOUND_EQ: &str =
    "Option[T KNOWS EQUALITY] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END";

#[test]
fn generic_enum_with_a_bounded_parameter_gets_equality() {
    let out = run(prog(&format!(
        r#"{OPTION}
{BOUND_EQ}
INVOKE PRINT(Option.Some(1) == Option.Some(1));
INVOKE PRINT(Option.Some(1) == Option.Some(2));
INVOKE PRINT(Option.Some("a") == Option.Some("a"));
INVOKE PRINT(Option.Nothing == Option.Nothing);
INVOKE PRINT(Option.Some(1) == Option.Nothing);
INVOKE PRINT(Option.Some(Option.Some(1)) == Option.Some(Option.Some(1)));
INVOKE PRINT(Option.Some(Option.Some(1)) == Option.Some(Option.Some(2)));"#
    )))
    .unwrap();
    assert_eq!(
        out,
        ["TRUE", "FALSE", "TRUE", "TRUE", "FALSE", "TRUE", "FALSE"]
    );
}

#[test]
fn bound_parameter_name_does_not_have_to_match_the_declaration() {
    let out = run(prog(&format!(
        r#"{OPTION}
Option[X KNOWS EQUALITY] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END
INVOKE PRINT(Option.Some(1) == Option.Some(1));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
}

#[test]
fn generic_enum_gets_notequality_from_the_stacked_skill() {
    let out = run(prog(&format!(
        r#"{OPTION}
{BOUND_EQ}
Option[T KNOWS EQUALITY] KNOWS NOTEQUALITY WITH END
INVOKE PRINT(Option.Some(1) != Option.Some(2));
INVOKE PRINT(Option.Some(1) != Option.Some(1));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE"]);
}

#[test]
fn unbounded_parameter_is_rejected() {
    for header in [
        "Option[T] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END",
        "Option KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END",
        "Option[T KNOWS ADDITION] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END",
    ] {
        let err = run(prog(&format!("{OPTION}\n{header}"))).unwrap_err();
        assert!(
            err.contains("InstinctPayloadMissingSkill"),
            "{header}: {err}"
        );
    }
}

#[test]
fn every_parameter_that_is_used_needs_a_bound() {
    let decl = "ENUMS Result[T; F] Done(T); Failed(F); END";
    let err = run(prog(&format!(
        "{decl}\nResult[T KNOWS EQUALITY; F] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END"
    )))
    .unwrap_err();
    assert!(err.contains("InstinctPayloadMissingSkill"), "{err}");

    let out = run(prog(&format!(
        r#"{decl}
Result[T KNOWS EQUALITY; F KNOWS EQUALITY] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END
INVOKE PRINT(Result.Done(1) == Result.Done(1));
INVOKE PRINT(Result.Failed("x") == Result.Failed("y"));
INVOKE PRINT(Result.Done(1) == Result.Failed("x"));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE", "FALSE"]);
}

#[test]
fn payload_without_equality_fails_when_compared() {
    let err = run(prog(&format!(
        r#"{OPTION}
{BOUND_EQ}
ENUMS Days Monday; END
INVOKE PRINT(Option.Some(Days.Monday) == Option.Some(Days.Monday));"#
    )))
    .unwrap_err();
    assert!(err.contains("TraitErrMissingDeclaration"), "{err}");
}

const SHOW: &str = "KNOWS PRINTABLE WITH IMPL show(x) BY INSTINCT; END";

#[test]
fn enum_without_payloads_is_printed_by_variant() {
    let out = run(prog(&format!(
        r#"ENUMS Days Monday; Tuesday; END
Days {SHOW}
INVOKE PRINT(Days.Monday);
INVOKE PRINT(show(Days.Tuesday));"#
    )))
    .unwrap();
    assert_eq!(out, ["Days.Monday", "Days.Tuesday"]);
}

#[test]
fn payloads_are_shown_with_their_own_show() {
    let out = run(prog(&format!(
        r#"ENUMS Opt Some(INT); Pair(STR, INT); Nothing; END
Opt {SHOW}
INVOKE PRINT(Opt.Some(1));
INVOKE PRINT(Opt.Pair("a", 2));
INVOKE PRINT(Opt.Nothing);"#
    )))
    .unwrap();
    assert_eq!(out, ["Opt.Some(1)", "Opt.Pair(a, 2)", "Opt.Nothing"]);
}

#[test]
fn custom_show_of_a_payload_is_respected() {
    let out = run(prog(&format!(
        r#"ENUMS A X; END
A KNOWS PRINTABLE WITH
  IMPL show(x) RETURN "an A";
END
ENUMS B Wrap(A); END
B {SHOW}
INVOKE PRINT(B.Wrap(A.X));"#
    )))
    .unwrap();
    assert_eq!(out, ["B.Wrap(an A)"]);
}

#[test]
fn generic_enum_is_printable_with_a_bound() {
    let out = run(prog(&format!(
        r#"{OPTION}
Option[T KNOWS PRINTABLE] KNOWS PRINTABLE WITH IMPL show(x) BY INSTINCT; END
INVOKE PRINT(Option.Some(5));
INVOKE PRINT(Option.Some(Option.Some(5)));
INVOKE PRINT(Option.Nothing);"#
    )))
    .unwrap();
    assert_eq!(
        out,
        [
            "Option.Some(5)",
            "Option.Some(Option.Some(5))",
            "Option.Nothing"
        ]
    );
}

#[test]
fn printable_needs_printable_payloads() {
    let err = run(prog(&format!("{OPTION}\nOption {SHOW}"))).unwrap_err();
    assert!(err.contains("InstinctPayloadMissingSkill"), "{err}");

    let err = run(prog(&format!(
        "ENUMS A X; END\nENUMS B Wrap(A); END\nB {SHOW}"
    )))
    .unwrap_err();
    assert!(err.contains("InstinctPayloadMissingSkill"), "{err}");
}

#[test]
fn printing_is_opt_in() {
    let res = run(prog("ENUMS Days Monday; END\nINVOKE PRINT(Days.Monday);"));
    assert!(res.is_err());
}

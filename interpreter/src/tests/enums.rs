use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const EQ: &str = "KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END";
const NEQ: &str = "KNOWS NOTEQUALITY WITH IMPL notequality(a, b) BY INSTINCT; END";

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
    let err = run(prog(&format!("ENUMS Opt[T] Some(T); Nothing; END\nOpt {EQ}"))).unwrap_err();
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

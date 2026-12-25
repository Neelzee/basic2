use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const MAYBE: &str = "ENUMS Maybe[T] Something(T); Nothing; END";
const DAYS: &str = "ENUMS Days Monday; Tuesday; END";

#[test]
fn argument_must_match_the_declared_parameter_type() {
    let f = "DECL f(INT) : INT;\nIMPL f(x) RETURN x;";
    let out = run(prog(&format!("{f}\nINVOKE PRINT(f(1));"))).unwrap();
    assert_eq!(out, ["1"]);
    let err = run(prog(&format!("{f}\nINVOKE PRINT(f(\"a\"));"))).unwrap_err();
    assert!(err.contains("ArgumentTypeMismatch"), "{err}");
}

#[test]
fn unconstrained_generic_parameter_accepts_anything() {
    let f = "DECL id[T](T) : T;\nIMPL id(x) RETURN x;";
    let out = run(prog(&format!(
        "{f}\nINVOKE PRINT(id(1));\nINVOKE PRINT(id(\"a\"));\nINVOKE PRINT(id([1]));"
    )))
    .unwrap();
    assert_eq!(out, ["1", "a", "[1]"]);
}

#[test]
fn generic_used_twice_in_a_signature_binds_one_type() {
    let f = "DECL same[T](T, T) : T;\nIMPL same(a, b) RETURN a;";
    run(prog(&format!("{f}\nINVOKE PRINT(same(1, 2));"))).unwrap();
    let err = run(prog(&format!("{f}\nINVOKE PRINT(same(1, \"a\"));"))).unwrap_err();
    assert!(err.contains("GenericConflict"), "{err}");
}

#[test]
fn bounded_generic_parameter_needs_the_skill_at_the_call_site() {
    let f = "DECL shown[T KNOWS PRINTABLE](T) : NIL;\nIMPL shown(x) INVOKE PRINT(x);";
    run(prog(&format!("{f}\nINVOKE shown(1);"))).unwrap();
    let err = run(prog(&format!("{DAYS}\n{f}\nINVOKE shown(Days.Monday);"))).unwrap_err();
    assert!(err.contains("GenericBoundNotMet"), "{err}");
}

#[test]
fn bounded_generic_parameter_accepts_an_enum_that_learned_the_skill() {
    let f = "DECL shown[T KNOWS PRINTABLE](T) : NIL;\nIMPL shown(x) INVOKE PRINT(x);";
    let show = "Days KNOWS PRINTABLE WITH IMPL show(x) BY INSTINCT; END";
    let out = run(prog(&format!(
        "{DAYS}\n{show}\n{f}\nINVOKE shown(Days.Monday);"
    )))
    .unwrap();
    assert_eq!(out, ["Days.Monday"]);
}

#[test]
fn applied_enum_argument_checks_its_type_argument() {
    let f = "DECL f(Maybe[INT]) : INT;\nIMPL f(m) RETURN 1;";
    run(prog(&format!(
        "{MAYBE}\n{f}\nINVOKE f(Maybe.Something(1));"
    )))
    .unwrap();
    let err = run(prog(&format!(
        "{MAYBE}\n{f}\nINVOKE f(Maybe.Something(\"x\"));"
    )))
    .unwrap_err();
    assert!(err.contains("ArgumentTypeMismatch"), "{err}");
}

#[test]
fn variant_without_payload_fits_any_application() {
    let f = "DECL f(Maybe[INT]) : INT;\nIMPL f(m) RETURN 1;";
    run(prog(&format!("{MAYBE}\n{f}\nINVOKE f(Maybe.Nothing);"))).unwrap();
}

#[test]
fn empty_list_fits_any_list_parameter() {
    let f = "DECL g([INT]) : INT;\nIMPL g(xs) RETURN 1;";
    run(prog(&format!("{f}\nINVOKE g([]);\nINVOKE g([1, 2]);"))).unwrap();
    let err = run(prog(&format!("{f}\nINVOKE g([\"a\"]);"))).unwrap_err();
    assert!(err.contains("ArgumentTypeMismatch"), "{err}");
}

#[test]
fn enum_argument_must_be_that_enum() {
    let f = "DECL f(Days) : INT;\nIMPL f(d) RETURN 1;";
    run(prog(&format!("{DAYS}\n{f}\nINVOKE f(Days.Monday);"))).unwrap();
    let err = run(prog(&format!("{DAYS}\n{f}\nINVOKE f(1);"))).unwrap_err();
    assert!(err.contains("ArgumentTypeMismatch"), "{err}");
}

#[test]
fn annotated_variable_must_match_its_value() {
    run(prog(
        "LET a: INT = 1;\nLET b: [INT] = [];\nLET c: [BOOL] = [];",
    ))
    .unwrap();
    let err = run(prog("LET a: INT = \"x\";")).unwrap_err();
    assert!(err.contains("VariableTypeMismatch"), "{err}");
}

#[test]
fn annotated_variable_checks_applied_types() {
    run(prog(&format!(
        "{MAYBE}\nLET a: Maybe[INT] = Maybe.Something(1);\nLET b: Maybe[INT] = Maybe.Nothing;"
    )))
    .unwrap();
    let err = run(prog(&format!(
        "{MAYBE}\nLET a: Maybe[INT] = Maybe.Something(\"x\");"
    )))
    .unwrap_err();
    assert!(err.contains("VariableTypeMismatch"), "{err}");
}

#[test]
fn nested_enum_payload_checks_the_applied_type() {
    let wrap = "ENUMS Wrap Inner(Maybe[INT]); END";
    run(prog(&format!(
        "{MAYBE}\n{wrap}\nLET a = Wrap.Inner(Maybe.Something(1));"
    )))
    .unwrap();
    let err = run(prog(&format!(
        "{MAYBE}\n{wrap}\nLET a = Wrap.Inner(Maybe.Something(\"x\"));"
    )))
    .unwrap_err();
    assert!(err.contains("EnumTypeMissmatch"), "{err}");
}

#[test]
fn recursive_generic_enum_keeps_one_element_type() {
    let chain = "ENUMS Chain[T] Link(T, Chain[T]); Stop; END";
    run(prog(&format!(
        "{chain}\nLET a = Chain.Link(1, Chain.Link(2, Chain.Stop));"
    )))
    .unwrap();
    let err = run(prog(&format!(
        "{chain}\nLET a = Chain.Link(1, Chain.Link(\"a\", Chain.Stop));"
    )))
    .unwrap_err();
    assert!(err.contains("GenericConflict"), "{err}");
}

#[test]
fn empty_list_fits_a_list_payload() {
    run(prog(
        "ENUMS Boxed Ints([INT]); END\nLET a = Boxed.Ints([]);",
    ))
    .unwrap();
}

#[test]
fn self_type_payload_must_be_the_enum_itself() {
    let enums = "ENUMS Expr Num(INT); Add(IT, IT); END";
    run(prog(&format!(
        "{enums}\nLET a = Expr.Add(Expr.Num(1), Expr.Num(2));"
    )))
    .unwrap();
    let err = run(prog(&format!("{enums}\nLET a = Expr.Add(1, 2);"))).unwrap_err();
    assert!(err.contains("EnumTypeMissmatch"), "{err}");
}

use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const MAYBE: &str = "ENUMS Maybe[T] Something(T); Nothing; END";
const PAIR: &str = "ENUMS Pair[T] Both(T, T); END";
const SHOWN: &str = "ENUMS Shown[T KNOWS PRINTABLE] One(T); END";
const DAYS: &str = "ENUMS Days Monday; Tuesday; END";
const DAYS_SHOW: &str = "KNOWS PRINTABLE WITH IMPL show(x) BY INSTINCT; END";

#[test]
fn unconstrained_generic_accepts_any_type() {
    run(prog(&format!(
        r#"{MAYBE}
LET a = Maybe.Something(1);
LET b = Maybe.Something("x");
LET c = Maybe.Something([1, 2]);
LET d = Maybe.Something((1, "a"));
LET e = Maybe.Something(1.5);
LET f = Maybe.Something(TRUE);"#
    )))
    .unwrap();
}

#[test]
fn generic_used_twice_must_bind_to_one_type() {
    run(prog(&format!("{PAIR}\nLET a = Pair.Both(1, 2);"))).unwrap();
    let err = run(prog(&format!("{PAIR}\nLET a = Pair.Both(1, \"a\");"))).unwrap_err();
    assert!(err.contains("GenericConflict"), "{err}");
}

#[test]
fn conflicting_lists_are_a_conflict() {
    run(prog(&format!("{PAIR}\nLET a = Pair.Both([1], [2]);"))).unwrap();
    let err = run(prog(&format!("{PAIR}\nLET a = Pair.Both([1], [\"a\"]);"))).unwrap_err();
    assert!(err.contains("GenericConflict"), "{err}");
}

#[test]
fn variants_of_one_enum_count_as_one_type() {
    run(prog(&format!(
        "{DAYS}\n{PAIR}\nLET a = Pair.Both(Days.Monday, Days.Tuesday);"
    )))
    .unwrap();
}

#[test]
fn bounded_generic_accepts_a_type_with_the_skill() {
    run(prog(&format!(
        "{SHOWN}\nLET a = Shown.One(1);\nLET b = Shown.One(\"x\");"
    )))
    .unwrap();
}

#[test]
fn bounded_generic_rejects_a_type_without_the_skill() {
    let err = run(prog(&format!(
        "{DAYS}\n{SHOWN}\nLET a = Shown.One(Days.Monday);"
    )))
    .unwrap_err();
    assert!(err.contains("GenericBoundNotMet"), "{err}");
}

#[test]
fn bounded_generic_accepts_an_enum_once_it_knows_the_skill() {
    run(prog(&format!(
        "{DAYS}\nDays {DAYS_SHOW}\n{SHOWN}\nLET a = Shown.One(Days.Monday);"
    )))
    .unwrap();
}

#[test]
fn bounded_generic_checks_lists_and_tuples_by_their_own_skill() {
    run(prog(&format!(
        "{SHOWN}\nLET a = Shown.One([1]);\nLET b = Shown.One((1, \"a\"));"
    )))
    .unwrap();
}

#[test]
fn primitive_payload_must_match_exactly() {
    let enums = "ENUMS Boxed Int(INT); Text(STR); END";
    run(prog(&format!(
        "{enums}\nLET a = Boxed.Int(1);\nLET b = Boxed.Text(\"x\");"
    )))
    .unwrap();
    let err = run(prog(&format!("{enums}\nLET a = Boxed.Int(\"x\");"))).unwrap_err();
    assert!(err.contains("EnumTypeMissmatch"), "{err}");
}

#[test]
fn list_payload_is_checked_by_element_type() {
    let enums = "ENUMS Boxed Ints([INT]); END";
    run(prog(&format!("{enums}\nLET a = Boxed.Ints([1, 2]);"))).unwrap();
    let err = run(prog(&format!("{enums}\nLET a = Boxed.Ints([\"a\"]);"))).unwrap_err();
    assert!(err.contains("EnumTypeMissmatch"), "{err}");
}

#[test]
fn tuple_payload_is_checked_componentwise() {
    let enums = "ENUMS Boxed Entry((STR, INT)); END";
    run(prog(&format!("{enums}\nLET a = Boxed.Entry((\"a\", 1));"))).unwrap();
    let err = run(prog(&format!("{enums}\nLET a = Boxed.Entry((1, \"a\"));"))).unwrap_err();
    assert!(err.contains("EnumTypeMissmatch"), "{err}");
}

#[test]
fn generic_inside_a_list_payload_binds_the_element_type() {
    let enums = "ENUMS Many[T] Both([T], T); END";
    run(prog(&format!("{enums}\nLET a = Many.Both([1, 2], 3);"))).unwrap();
    let err = run(prog(&format!("{enums}\nLET a = Many.Both([1, 2], \"a\");"))).unwrap_err();
    assert!(err.contains("GenericConflict"), "{err}");
}

#[test]
fn enum_payload_must_be_that_enum() {
    let enums = format!("{DAYS}\nENUMS Wrapper Day(Days); END");
    run(prog(&format!("{enums}\nLET a = Wrapper.Day(Days.Monday);"))).unwrap();
    let err = run(prog(&format!("{enums}\nLET a = Wrapper.Day(1);"))).unwrap_err();
    assert!(err.contains("EnumTypeMissmatch"), "{err}");
}

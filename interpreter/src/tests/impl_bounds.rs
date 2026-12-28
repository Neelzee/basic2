use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const OPTION: &str = "ENUMS Option[T] Some(T); Nothing; END";
const OPTION_EQ: &str =
    "Option[T KNOWS EQUALITY] KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END";
const DAYS: &str = "ENUMS Days Monday; Tuesday; END";
const DAYS_EQ: &str = "Days KNOWS EQUALITY WITH IMPL equality(a, b) BY INSTINCT; END";
const HOLDER: &str = "ENUMS Holder[T KNOWS EQUALITY] One(T); END";

fn setup() -> String {
    format!("{DAYS}\n{OPTION}\n{OPTION_EQ}")
}

fn missing(body: &str, skill: &str) {
    let err = run(prog(body)).unwrap_err();
    assert!(err.contains("TraitErrMissingDeclaration"), "{err}");
    assert!(err.contains(skill), "{err}");
    assert!(err.contains("TypeVarGen"), "{err}");
}

#[test]
fn applied_type_knows_the_skill_when_its_argument_does() {
    let out = run(prog(&format!(
        "{}\nINVOKE PRINT(Option.Some(1) == Option.Some(1));\nINVOKE PRINT(Option.Some(1) == Option.Some(2));",
        setup()
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE"]);
}

#[test]
fn applied_type_does_not_know_the_skill_when_its_argument_does_not() {
    missing(
        &format!(
            "{}\nINVOKE PRINT(Option.Some(Days.Monday) == Option.Some(Days.Monday));",
            setup()
        ),
        "EQUALITY",
    );
}

#[test]
fn applied_type_knows_the_skill_once_its_argument_learns_it() {
    let out = run(prog(&format!(
        "{}\n{DAYS_EQ}\nINVOKE PRINT(Option.Some(Days.Monday) == Option.Some(Days.Monday));",
        setup()
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
}

#[test]
fn bound_is_checked_through_nested_applications() {
    let out = run(prog(&format!(
        "{}\nINVOKE PRINT(Option.Some(Option.Some(1)) == Option.Some(Option.Some(1)));",
        setup()
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
    missing(
        &format!(
            "{}\nINVOKE PRINT(Option.Some(Option.Some(Days.Monday)) == Option.Some(Option.Some(Days.Monday)));",
            setup()
        ),
        "EQUALITY",
    );
}

#[test]
fn variant_without_payload_satisfies_any_bound() {
    let out = run(prog(&format!(
        "{}\nINVOKE PRINT(Option.Nothing == Option.Nothing);",
        setup()
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
}

#[test]
fn enum_bound_accepts_an_applied_type_with_a_good_argument() {
    run(prog(&format!(
        "{}\n{HOLDER}\nLET h = Holder.One(Option.Some(1));\nLET n = Holder.One(Option.Nothing);",
        setup()
    )))
    .unwrap();
}

#[test]
fn enum_bound_rejects_an_applied_type_with_a_bad_argument() {
    let err = run(prog(&format!(
        "{}\n{HOLDER}\nLET h = Holder.One(Option.Some(Days.Monday));",
        setup()
    )))
    .unwrap_err();
    assert!(err.contains("GenericBoundNotMet"), "{err}");
}

#[test]
fn enum_bound_accepts_it_after_the_argument_learns_the_skill() {
    run(prog(&format!(
        "{}\n{DAYS_EQ}\n{HOLDER}\nLET h = Holder.One(Option.Some(Days.Monday));",
        setup()
    )))
    .unwrap();
}

#[test]
fn function_bound_checks_the_arguments_of_an_applied_type() {
    let f = "DECL same[T KNOWS EQUALITY](T) : INT;\nIMPL same(x) RETURN 1;";
    let out = run(prog(&format!(
        "{}\n{f}\nINVOKE PRINT(same(Option.Some(1)));",
        setup()
    )))
    .unwrap();
    assert_eq!(out, ["1"]);
    let err = run(prog(&format!(
        "{}\n{f}\nINVOKE PRINT(same(Option.Some(Days.Monday)));",
        setup()
    )))
    .unwrap_err();
    assert!(err.contains("GenericBoundNotMet"), "{err}");
}

#[test]
fn applied_type_arguments_are_reported_as_their_enum_not_the_variant() {
    let err = run(prog(&format!(
        "{}\n{HOLDER}\nLET h = Holder.One(Option.Some(Days.Monday));",
        setup()
    )))
    .unwrap_err();
    assert!(err.contains("GenericBoundNotMet"), "{err}");
    assert!(err.contains("EnumType"), "{err}");
    assert!(!err.contains("EnumVariant"), "{err}");
}

const LIST_EQ: &str = 
    "[T KNOWS EQUALITY] KNOWS EQUALITY WITH IMPL equality(a, b) DOES RETURN LENGTH(a) == LENGTH(b); END END";

#[test]
fn list_knows_the_skill_when_its_element_does() {
    let out = run(prog(&format!(
        "{LIST_EQ}\nINVOKE PRINT([1] == [1]);\nINVOKE PRINT([1] == [2, 3]);"
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE"]);
}

#[test]
fn list_does_not_know_the_skill_when_its_element_does_not() {
    let err = run(prog(&format!(
        "{DAYS}\n{LIST_EQ}\nINVOKE PRINT([Days.Monday] == [Days.Monday]);"
    )))
    .unwrap_err();
    assert!(err.contains("TraitErrMissingDeclaration"), "{err}");
    assert!(err.contains("EQUALITY"), "{err}");
}

#[test]
fn list_bound_is_checked_through_nesting() {
    let out = run(prog(&format!(
        "{LIST_EQ}\nINVOKE PRINT([[1]] == [[1]]);"
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
}

#[test]
fn empty_lists_satisfy_the_bound() {
    let out = run(prog(&format!("{LIST_EQ}\nINVOKE PRINT([] == []);"))).unwrap();
    assert_eq!(out, ["TRUE"]);
}

const PAIR_EQ: &str = "(F KNOWS EQUALITY, S KNOWS EQUALITY) KNOWS EQUALITY WITH IMPL equality(a, b) DOES RETURN TRUE; END END";

#[test]
fn tuple_knows_the_skill_when_both_parts_do() {
    let out = run(prog(&format!("{PAIR_EQ}\nINVOKE PRINT((1, 2) == (3, 4));"))).unwrap();
    assert_eq!(out, ["TRUE"]);
}

#[test]
fn tuple_does_not_know_the_skill_when_one_part_does_not() {
    let err = run(prog(&format!(
        "{DAYS}\n{PAIR_EQ}\nINVOKE PRINT((1, Days.Monday) == (1, Days.Monday));"
    )))
    .unwrap_err();
    assert!(err.contains("TraitErrMissingDeclaration"), "{err}");
    assert!(err.contains("EQUALITY"), "{err}");
}

#[test]
fn tuple_bound_can_be_on_a_single_part() {
    let out = run(prog(&format!(
        "{DAYS}\n(F KNOWS EQUALITY, S) KNOWS EQUALITY WITH IMPL equality(a, b) DOES RETURN TRUE; END END\nINVOKE PRINT((1, Days.Monday) == (2, Days.Tuesday));"
    )))
    .unwrap();
    assert_eq!(out, ["TRUE"]);
}

use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const MAYBE: &str = "ENUMS Maybe[T] Something(T); Nothing; END";
const DAYS: &str = "ENUMS Days Monday; Tuesday; END";

fn mismatch(body: &str) {
    let err = run(prog(body)).unwrap_err();
    assert!(err.contains("VariableTypeMismatch"), "{err}");
}

#[test]
fn annotated_variable_keeps_its_type_when_reassigned() {
    let out = run(prog("LET a: INT = 1;\na = 2;\nINVOKE PRINT(a);")).unwrap();
    assert_eq!(out, ["2"]);
    mismatch("LET a: INT = 1;\na = \"x\";");
}

#[test]
fn annotation_survives_a_reassignment() {
    run(prog("LET xs: [INT] = [];\nxs = [];\nxs = [1];")).unwrap();
    mismatch("LET xs: [INT] = [];\nxs = [];\nxs = [\"a\"];");
}

#[test]
fn unannotated_variable_keeps_the_type_of_its_value() {
    let out = run(prog("LET a = 1;\na = 2;\nINVOKE PRINT(a);")).unwrap();
    assert_eq!(out, ["2"]);
    mismatch("LET a = 1;\na = \"x\";");
}

#[test]
fn compound_assignment_keeps_the_type() {
    let out = run(prog("LET n = 1;\nn += 2;\nINVOKE PRINT(n);")).unwrap();
    assert_eq!(out, ["3"]);
}

#[test]
fn enum_variable_can_change_variant_but_not_enum() {
    run(prog(&format!(
        "{DAYS}\nLET d = Days.Monday;\nd = Days.Tuesday;"
    )))
    .unwrap();
    mismatch(&format!("{DAYS}\nLET d = Days.Monday;\nd = 1;"));
}

#[test]
fn applied_enum_variable_keeps_its_type_argument() {
    run(prog(&format!(
        "{MAYBE}\nLET m = Maybe.Something(1);\nm = Maybe.Something(2);\nm = Maybe.Nothing;"
    )))
    .unwrap();
    mismatch(&format!(
        "{MAYBE}\nLET m = Maybe.Something(1);\nm = Maybe.Something(\"x\");"
    ));
}

#[test]
fn empty_list_variable_takes_its_element_type_from_the_first_assignment() {
    run(prog("LET xs = [];\nxs = [1];\nxs = [2, 3];")).unwrap();
    mismatch("LET xs = [];\nxs = [1];\nxs = [\"a\"];");
}

#[test]
fn reassignment_in_an_inner_scope_is_checked_too() {
    let out = run(prog(
        "LET a = 1;\nIF (TRUE) THEN\n  a = 2;\nFI\nINVOKE PRINT(a);",
    ))
    .unwrap();
    assert_eq!(out, ["2"]);
    mismatch("LET a = 1;\nIF (TRUE) THEN\n  a = \"x\";\nFI");
}

#[test]
fn struct_field_reassignment_is_checked_against_the_field_type() {
    let person =
        "STRUCTURE P WHERE DECL age : INT; END\nLET me = STRUCTURE P WITH IMPL age = 1; END;";
    let out = run(prog(&format!(
        "{person}\nme::age = 2;\nINVOKE PRINT(me::age);"
    )))
    .unwrap();
    assert_eq!(out, ["2"]);
    mismatch(&format!("{person}\nme::age = \"x\";"));
}

#[test]
fn wildcard_in_a_binding_is_refined_by_later_occurrences() {
    let triple = "ENUMS Triple[T] Three(T, T, T); END";
    run(prog(&format!(
        "{triple}\nLET a = Triple.Three([], [1], [2]);"
    )))
    .unwrap();
    let err = run(prog(&format!(
        "{triple}\nLET a = Triple.Three([], [1], [\"a\"]);"
    )))
    .unwrap_err();
    assert!(err.contains("GenericConflict"), "{err}");
}

#[test]
fn list_element_write() {
    let out = run(prog(
        "LET xs: [INT] = [1, 2, 3];\nxs[1] = 9;\nINVOKE PRINT(xs[0]);\nINVOKE PRINT(xs[1]);\nINVOKE PRINT(xs[2]);",
    ))
    .unwrap();
    assert_eq!(out, ["1", "9", "3"]);
}

#[test]
fn list_element_write_with_operator() {
    let out = run(prog("LET xs = [1, 2];\nxs[0] += 5;\nINVOKE PRINT(xs[0]);")).unwrap();
    assert_eq!(out, ["6"]);
}

#[test]
fn nested_list_element_write() {
    let out = run(prog(
        "LET g = [[1, 2], [3, 4]];\ng[1][0] = 7;\nINVOKE PRINT(g[0][0]);\nINVOKE PRINT(g[1][0]);\nINVOKE PRINT(g[1][1]);",
    ))
    .unwrap();
    assert_eq!(out, ["1", "7", "4"]);
}

#[test]
fn list_element_write_out_of_bounds() {
    let err = run(prog("LET xs = [1];\nxs[1] = 2;")).unwrap_err();
    assert!(err.contains("IndexingErrorOutOfBounds"), "{err}");
    let err = run(prog("LET xs = [1];\nxs[0 - 1] = 2;")).unwrap_err();
    assert!(err.contains("IndexingErrorOutOfBounds"), "{err}");
}

#[test]
fn list_element_write_keeps_element_type() {
    mismatch("LET xs: [INT] = [1];\nxs[0] = \"a\";");
}

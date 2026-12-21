use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const DECLS: &str = r#"
ENUMS Option[T] Some(T); Nothing; END
DECL find(INT) : Option[INT];
IMPL find(n) RETURN Option.Some(n);
DECL pair(INT, INT) : (INT, INT);
IMPL pair(a, b) RETURN (a, b);
DECL twice(INT) : [INT];
IMPL twice(a) RETURN [a, a];
DECL wrapped(INT, INT) : Option[INT];
IMPL wrapped(a, b) RETURN Option.Some((a, b));
"#;

#[test]
fn enum_payload_is_evaluated_when_returned_from_a_function() {
    let out = run(prog(&format!(
        r#"{DECLS}
WHEN find(3) THEN
  Option.Some(n) FOLLOWS INVOKE PRINT(n); END
  Option.Nothing FOLLOWS INVOKE PRINT("none"); END
END"#
    )))
    .unwrap();
    assert_eq!(out, ["3"]);
}

#[test]
fn tuple_elements_are_evaluated_when_returned_from_a_function() {
    let out = run(prog(&format!(
        r#"{DECLS}
WHEN pair(1, 2) THEN
  (a, b) FOLLOWS INVOKE PRINT(a); INVOKE PRINT(b); END
END"#
    )))
    .unwrap();
    assert_eq!(out, ["1", "2"]);
}

#[test]
fn list_elements_are_evaluated_when_returned_from_a_function() {
    let out = run(prog(&format!(
        r#"{DECLS}
WHEN twice(7) THEN
  [x, y] FOLLOWS INVOKE PRINT(x); INVOKE PRINT(y); END
END"#
    )))
    .unwrap();
    assert_eq!(out, ["7", "7"]);
}

#[test]
fn nested_values_are_evaluated() {
    let out = run(prog(&format!(
        r#"{DECLS}
WHEN wrapped(4, 5) THEN
  Option.Some((a, b)) FOLLOWS INVOKE PRINT(a); INVOKE PRINT(b); END
END"#
    )))
    .unwrap();
    assert_eq!(out, ["4", "5"]);
}

#[test]
fn values_keep_what_they_held_when_built() {
    let out = run(prog(&format!(
        r#"{DECLS}
LET n = 1;
LET o = Option.Some(n);
n = 2;
WHEN o THEN
  Option.Some(m) FOLLOWS INVOKE PRINT(m); END
END"#
    )))
    .unwrap();
    assert_eq!(out, ["1"]);
}

#[test]
fn undefined_variable_inside_a_value_is_an_error() {
    let err = run(prog("LET t = (1, missing);")).unwrap_err();
    assert!(err.contains("UndefinedVariable"), "{err}");
}

#[test]
fn struct_fields_are_evaluated_when_returned_from_a_function() {
    let out = run(prog(
        r#"STRUCTURE Person WHERE
  DECL age : INT;
END
DECL make(INT) : Person;
IMPL make(a) RETURN STRUCTURE Person WITH
  IMPL age = a;
END;
LET p = make(5);
INVOKE PRINT(p::age);"#,
    ))
    .unwrap();
    assert_eq!(out, ["5"]);
}

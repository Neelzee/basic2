use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const SKILLS: &str = r#"SKILL Loud WHERE
  DECL shout(IT) : STR;
END
SKILL Quiet WHERE
  DECL shout(IT) : STR;
END
INT KNOWS Loud WITH
  IMPL shout(x) DOES
    RETURN "LOUD";
  END
END
INT KNOWS Quiet WITH
  IMPL shout(x) DOES
    RETURN "quiet";
  END
END
DECL scale(INT, INT) : INT;
IMPL scale(x, by) DOES
  RETURN x * by;
END
"#;

fn with_skills(body: &str) -> &'static str {
    prog(&format!("{SKILLS}{body}"))
}

#[test]
fn receiver_becomes_the_first_argument() {
    let out = run(with_skills("INVOKE PRINT(scale(3) ON 2);")).unwrap();
    assert_eq!(out, ["6"]);
}

#[test]
fn receiver_can_be_a_variable() {
    let out = run(with_skills("LET n = 5;\nINVOKE PRINT(scale(2) ON n);")).unwrap();
    assert_eq!(out, ["10"]);
}

#[test]
fn invoke_statement_accepts_a_receiver() {
    let out = run(with_skills(
        "DECL shown(INT, INT) : NIL;\nIMPL shown(x, y) INVOKE PRINT(x + y);\nINVOKE shown(1) ON 2;",
    ))
    .unwrap();
    assert_eq!(out, ["3"]);
}

#[test]
fn receiver_is_a_primary_expression_so_operators_stay_outside() {
    let out = run(with_skills("INVOKE PRINT(scale(3) ON 2 + 1);")).unwrap();
    assert_eq!(out, ["7"]);
}

#[test]
fn grouped_receiver_takes_the_whole_expression() {
    let out = run(with_skills("INVOKE PRINT(scale(3) ON (2 + 1));")).unwrap();
    assert_eq!(out, ["9"]);
}

#[test]
fn nested_method_call_needs_a_group() {
    let out = run(with_skills("INVOKE PRINT(scale(2) ON (scale(3) ON 2));")).unwrap();
    assert_eq!(out, ["12"]);
}

#[test]
fn skill_qualifier_picks_between_colliding_methods() {
    let loud = run(with_skills("INVOKE PRINT(shout() ON 1 AS Loud);")).unwrap();
    assert_eq!(loud, ["LOUD"]);
    let quiet = run(with_skills("INVOKE PRINT(shout() ON 1 AS Quiet);")).unwrap();
    assert_eq!(quiet, ["quiet"]);
}

#[test]
fn unknown_skill_is_an_error() {
    let result = run(with_skills("INVOKE PRINT(shout() ON 1 AS Nope);"));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn skill_without_an_implementation_for_the_receiver_fails() {
    let result = run(with_skills("INVOKE PRINT(shout() ON \"s\" AS Loud);"));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn missing_function_is_reported() {
    let result = run(with_skills("INVOKE PRINT(nothing() ON 1);"));
    assert!(result.is_err(), "{result:?}");
}

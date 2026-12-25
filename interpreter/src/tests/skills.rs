use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const GREETER: &str = r#"
SKILL Greeter WHERE
  DECL greet(IT) : STR;
  DECL loud(IT) : STR;
  IMPL loud(x) RETURN "HEY";
END
"#;

#[test]
fn default_method_is_used_when_the_type_does_not_implement_it() {
    let out = run(prog(&format!(
        r#"{GREETER}
INT KNOWS Greeter WITH
  IMPL greet(n) RETURN "hi";
END
INVOKE PRINT(greet(5));
INVOKE PRINT(loud(5));"#
    )))
    .unwrap();
    assert_eq!(out, ["hi", "HEY"]);
}

#[test]
fn type_can_override_a_default_method() {
    let out = run(prog(&format!(
        r#"{GREETER}
INT KNOWS Greeter WITH
  IMPL greet(n) RETURN "hi";
  IMPL loud(n) RETURN "HI!";
END
STR KNOWS Greeter WITH
  IMPL greet(n) RETURN "hello";
END
INVOKE PRINT(loud(5));
INVOKE PRINT(loud("x"));"#
    )))
    .unwrap();
    assert_eq!(out, ["HI!", "HEY"]);
}

#[test]
fn method_without_default_must_still_be_implemented() {
    let err = run(prog(&format!(
        "{GREETER}\nINT KNOWS Greeter WITH\n  IMPL loud(n) RETURN \"x\";\nEND"
    )))
    .unwrap_err();
    assert!(err.contains("TraitErrMissingMethod"), "{err}");
}

const NOT_SAME: &str = r#"
SKILL NotSame KNOWS EQUALITY WHERE
  DECL notsame(IT, IT) : BOOL;
  IMPL notsame(a, b) RETURN negation(equality(a, b));
END
"#;

#[test]
fn stacked_skill_is_built_from_its_prerequisite() {
    let out = run(prog(&format!(
        r#"{NOT_SAME}
INT KNOWS NotSame WITH
END
STR KNOWS NotSame WITH
END
INVOKE PRINT(notsame(1, 2));
INVOKE PRINT(notsame(2, 2));
INVOKE PRINT(notsame("a", "b"));"#
    )))
    .unwrap();
    assert_eq!(out, ["TRUE", "FALSE", "TRUE"]);
}

#[test]
fn prerequisite_must_be_known_first() {
    let err = run(prog(&format!(
        r#"{GREETER}
SKILL Polite KNOWS Greeter WHERE
  DECL bow(IT) : STR;
END
INT KNOWS Polite WITH
  IMPL bow(n) RETURN "bows";
END"#
    )))
    .unwrap_err();
    assert!(err.contains("MissingPrerequisite"), "{err}");

    let out = run(prog(&format!(
        r#"{GREETER}
SKILL Polite KNOWS Greeter WHERE
  DECL bow(IT) : STR;
END
INT KNOWS Greeter WITH
  IMPL greet(n) RETURN "hi";
END
INT KNOWS Polite WITH
  IMPL bow(n) RETURN "bows";
END
INVOKE PRINT(bow(1));"#
    )))
    .unwrap();
    assert_eq!(out, ["bows"]);
}

#[test]
fn prerequisite_that_is_a_default_only_skill_counts() {
    // Greeter's `loud` has a default, but `greet` does not, so a type
    // that only learned part of Greeter does not know it.
    let err = run(prog(&format!(
        r#"{GREETER}
SKILL Polite KNOWS Greeter WHERE
  DECL bow(IT) : STR;
END
INT KNOWS Polite WITH
  IMPL bow(n) RETURN "bows";
END"#
    )))
    .unwrap_err();
    assert!(err.contains("MissingPrerequisite"), "{err}");
}

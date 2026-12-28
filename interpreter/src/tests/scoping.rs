use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn function_does_not_see_its_callers_locals() {
    let result = run(prog(
        r#"DECL peek() : INT;
IMPL peek() DOES
  RETURN secret;
END
DECL caller() : INT;
IMPL caller() DOES
  LET secret = 7;
  RETURN peek();
END
INVOKE PRINT(caller());"#,
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn function_sees_globals_declared_before_the_call() {
    let out = run(prog(
        r#"LET base = 10;
DECL add(INT) : INT;
IMPL add(n) DOES
  RETURN base + n;
END
INVOKE PRINT(add(5));"#,
    ))
    .unwrap();
    assert_eq!(out, ["15"]);
}

#[test]
fn callers_local_does_not_shadow_a_global_inside_the_callee() {
    let out = run(prog(
        r#"LET base = 10;
DECL read() : INT;
IMPL read() DOES
  RETURN base;
END
DECL shadowing() : INT;
IMPL shadowing() DOES
  LET base = 99;
  RETURN read();
END
INVOKE PRINT(shadowing());"#,
    ))
    .unwrap();
    assert_eq!(out, ["10"]);
}

#[test]
fn function_sees_the_block_it_was_defined_in() {
    let out = run(prog(
        r#"DO
  LET inside = 3;
  DECL twice() : INT;
  IMPL twice() DOES
    RETURN inside * 2;
  END
  INVOKE PRINT(twice());
END"#,
    ))
    .unwrap();
    assert_eq!(out, ["6"]);
}

#[test]
fn function_defined_in_a_block_does_not_see_a_later_blocks_locals() {
    let result = run(prog(
        r#"DECL peek() : INT;
IMPL peek() DOES
  RETURN hidden;
END
DO
  LET hidden = 1;
  INVOKE PRINT(peek());
END"#,
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn recursion_keeps_its_own_locals_per_call() {
    let out = run(prog(
        r#"DECL sum(INT) : INT;
IMPL sum(n) DOES
  IF n == 0 THEN
    RETURN 0;
  FI
  LET rest = sum(n - 1);
  RETURN n + rest;
END
INVOKE PRINT(sum(4));"#,
    ))
    .unwrap();
    assert_eq!(out, ["10"]);
}

#[test]
fn function_returning_an_enum_from_a_when_branch() {
    let out = run(prog(
        r#"ENUMS Days
  Monday;
  Tuesday;
END
DECL tomorrow(Days) : Days;
IMPL tomorrow(day) DOES
  WHEN day THEN
    Days.Monday FOLLOWS
      RETURN Days.Tuesday;
    END
    Days.Tuesday FOLLOWS
      RETURN Days.Monday;
    END
  END
END
LET n: Days = tomorrow(Days.Monday);
INVOKE PRINT("ok");"#,
    ))
    .unwrap();
    assert_eq!(out, ["ok"]);
}

#[test]
#[ignore]
fn recursion_depth_probe() {
  for depth in 0..5000 {
      let src: &'static str = Box::leak(
          prog(&format!(
              r#"DECL down(INT) : INT;
IMPL down(n) DOES
IF n == 0 THEN
  RETURN 0;
FI
RETURN down(n - 1) + 1;
END
INVOKE PRINT(down({depth}));"#
          ))
          .to_string()
          .into_boxed_str(),
      );
      let out = run(src).unwrap();
      eprintln!("depth {depth}: ok {out:?}");
      assert_eq!(out, [depth.to_string()]);
  }
}

#[test]
#[ignore]
fn infinite_recursion_overflows_the_stack() {
  let out = run(prog(
      r#"DECL forever(INT) : INT;
IMPL forever(n) RETURN forever(n + 1);
INVOKE PRINT(forever(0));"#,
  ));
  assert!(out.is_err(), "{out:?}");
}

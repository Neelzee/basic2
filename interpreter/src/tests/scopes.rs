use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn assignment_in_a_block_updates_the_outer_variable() {
    let out = run(prog(
        r#"LET r: STR = "a";
IF (TRUE) THEN
  r = r + "b";
FI
INVOKE PRINT(r);"#,
    ))
    .unwrap();
    assert_eq!(out, ["ab"]);
}

#[test]
fn compound_assignment_in_a_block_updates_the_outer_variable() {
    let out = run(prog(
        r#"LET n = 1;
IF (TRUE) THEN
  n += 4;
FI
INVOKE PRINT(n);"#,
    ))
    .unwrap();
    assert_eq!(out, ["5"]);
}

#[test]
fn loop_counter_survives_iterations() {
    let out = run(prog(
        r#"LET i = 0;
WHILE (i < 3) DO
  i = i + 1;
END
INVOKE PRINT(i);"#,
    ))
    .unwrap();
    assert_eq!(out, ["3"]);
}

#[test]
fn assignment_in_a_function_updates_its_own_local() {
    let out = run(prog(
        r#"DECL f(INT) : INT;
IMPL f(n) DOES
  LET total = 0;
  IF (n > 0) THEN
    total = total + n;
  FI
  RETURN total;
END
INVOKE PRINT(f(4));
INVOKE PRINT(f(0));"#,
    ))
    .unwrap();
    assert_eq!(out, ["4", "0"]);
}

#[test]
fn declaring_again_in_a_block_shadows_without_changing_the_outer_variable() {
    let out = run(prog(
        r#"LET x = 1;
IF (TRUE) THEN
  LET x = 2;
  INVOKE PRINT(x);
FI
INVOKE PRINT(x);"#,
    ))
    .unwrap();
    assert_eq!(out, ["2", "1"]);
}

#[test]
fn assignment_to_a_variable_of_an_outer_scope_from_two_levels_down() {
    let out = run(prog(
        r#"LET x = 0;
IF (TRUE) THEN
  IF (TRUE) THEN
    x = 9;
  FI
FI
INVOKE PRINT(x);"#,
    ))
    .unwrap();
    assert_eq!(out, ["9"]);
}

use super::when::run_with_input;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn len_dispatches_on_str_and_any_list() {
    let out = run_with_input(
        prog(
            r#"INVOKE PRINT(LENGTH("héllo"));
INVOKE PRINT(LENGTH([1, 2, 3]));
INVOKE PRINT(LENGTH(["a"]));
INVOKE PRINT(LENGTH([TRUE, FALSE]));"#,
        ),
        &[],
    )
    .unwrap();
    assert_eq!(out, ["5", "3", "1", "2"]);
}

#[test]
fn append_returns_a_new_list_and_keeps_the_original() {
    let out = run_with_input(
        prog(
            r#"LET xs = [1, 2];
LET ys = APPEND(xs, 3);
INVOKE PRINT(LENGTH(xs));
INVOKE PRINT(LENGTH(ys));
LET zs = APPEND([], "a");
INVOKE PRINT(LENGTH(zs));"#,
        ),
        &[],
    )
    .unwrap();
    assert_eq!(out, ["2", "3", "1"]);
}

#[test]
fn append_rejects_an_element_of_another_type() {
    let res = run_with_input(prog(r#"LET xs = APPEND([1], "a");"#), &[]);
    assert!(res.is_err());
}

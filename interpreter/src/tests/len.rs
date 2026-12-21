use super::when::run_with_input;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn len_dispatches_on_str_and_any_list() {
    let out = run_with_input(
        prog(
            r#"INVOKE PRINT(len("héllo"));
INVOKE PRINT(len([1, 2, 3]));
INVOKE PRINT(len(["a"]));
INVOKE PRINT(len([TRUE, FALSE]));"#,
        ),
        &[],
    )
    .unwrap();
    assert_eq!(out, ["5", "3", "1", "2"]);
}

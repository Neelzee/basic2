use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn let_binds_a_function_and_invoke_calls_it() {
    let out = run(prog("LET X = PRINT;\nINVOKE X(5);")).unwrap();
    assert_eq!(out, ["5"]);
}

#[test]
fn annotated_function_type_needs_the_bound_skill() {
    let ok = "LET X : {INT => NIL} = PRINT;\nINVOKE X(5);";
    assert_eq!(run(prog(ok)).unwrap(), ["5"]);
    let src = "STRUCTURE Foo WHERE DECL a : INT; END\nLET X : {Foo => NIL} = PRINT;";
    assert!(run(prog(src)).unwrap_err().contains("VariableTypeMismatch"));
    let src = "STRUCTURE Foo WHERE DECL a : INT; END\nFoo KNOWS PRINTABLE WITH IMPL show(it) DOES RETURN \"f\"; END END\nLET X : {Foo => NIL} = PRINT;";
    assert_eq!(run(prog(src)).unwrap(), Vec::<String>::new());
}

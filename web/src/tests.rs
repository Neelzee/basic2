use super::*;

#[test]
fn trailing_operator_has_span() {
    let mut r = Repl::new();
    let res = r.eval("1 +");
    assert!(!res.ok());
    assert_eq!((res.line(), res.col()), (1, 3));
    assert!(!res.message().contains("[Error]"));
    assert!(!res.message().contains("  "));
}

#[test]
fn leftover_input_points_at_token() {
    let mut r = Repl::new();
    let res = r.eval("print 5");
    assert!(!res.ok());
    assert_eq!((res.line(), res.col()), (1, 7));
    assert!(!res.message().contains("[Error]"));
    assert!(!res.message().contains("  "));
}

#[test]
fn eval_puts_prints_in_stdout() {
    let mut r = Repl::new();
    let res = r.eval("INVOKE PRINT(5);");
    assert!(res.ok(), "{}", res.message());
    assert_eq!(res.stdout(), "5\n");
    let p = run_program("BEGIN MODULE M\nINVOKE PRINT(5);\nMODULE M END");
    assert_eq!(p.stdout(), res.stdout());
}

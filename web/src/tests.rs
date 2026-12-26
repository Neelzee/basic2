use super::*;

const IMPORT: &str = "IMPORT MODULE PRELUDE WITH TAKE FUNCTION PRINT; TAKE FUNCTION INPUT; TAKE SKILL PRINTABLE; TAKE SKILL EQUALITY; TAKE TYPE Hopefully; END";

fn repl() -> Repl {
    let mut r = Repl::new();
    let res = r.eval(IMPORT);
    assert!(res.ok(), "{}", res.message());
    r
}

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
    let mut r = repl();
    let res = r.eval("INVOKE PRINT(5);");
    assert!(res.ok(), "{}", res.message());
    assert_eq!(res.stdout(), "5\n");
    let p = run_program(&format!(
        "BEGIN MODULE M\n{IMPORT}\nINVOKE PRINT(5);\nMODULE M END"
    ));
    assert_eq!(p.stdout(), res.stdout());
}

#[test]
fn input_reads_pushed_lines_and_writes_the_prompt() {
    let mut r = repl();
    r.push_input("hello\nworld");
    let first = r.eval("INPUT(\"> \")");
    assert!(first.ok(), "{}", first.message());
    assert_eq!(first.output(), "Hopefully.Gotcha(\"hello\")");
    assert_eq!(first.stdout(), "> ");
    assert_eq!(
        r.eval("INPUT(\"\")").output(),
        "Hopefully.Gotcha(\"world\")"
    );
    assert_eq!(r.eval("INPUT(\"\")").output(), "Hopefully.Alas");
}

#[test]
fn reset_discards_queued_input() {
    let mut r = repl();
    r.push_input("left over");
    r.reset();
    assert!(r.eval(IMPORT).ok());
    assert_eq!(r.eval("INPUT(\"\")").output(), "Hopefully.Alas");
}

#[test]
fn run_program_with_input_feeds_stdin() {
    let src = &format!(
        "BEGIN MODULE M\n{IMPORT}\nWHEN INPUT(\"\") THEN\n  Hopefully.Gotcha(l) FOLLOWS INVOKE PRINT(l); END\n  Hopefully.Alas FOLLOWS INVOKE PRINT(\"none\"); END\nEND\nMODULE M END"
    );
    let with = run_program_with_input(src, "typed");
    assert!(with.ok(), "{}", with.message());
    assert_eq!(with.stdout(), "typed\n");
    let without = run_program(src);
    assert_eq!(without.stdout(), "none\n");
}

#[test]
fn a_greedy_import_brings_the_whole_prelude_into_scope() {
    let mut r = Repl::new();
    let res = r.eval("IMPORT MODULE PRELUDE GREEDILY;");
    assert!(res.ok(), "{}", res.message());
    let res = r.eval("INVOKE PRINT(5);");
    assert!(res.ok(), "{}", res.message());
    assert_eq!(res.stdout(), "5\n");
}

#[test]
fn the_baked_prelude_resolves_nested_modules() {
    let mut r = Repl::new();
    let res = r.eval("IMPORT MODULE PRELUDE;");
    assert!(res.ok(), "{}", res.message());
}

#[test]
fn a_module_that_is_not_baked_is_not_found() {
    let mut r = Repl::new();
    let res = r.eval("IMPORT MODULE Missing;");
    assert!(!res.ok());
}

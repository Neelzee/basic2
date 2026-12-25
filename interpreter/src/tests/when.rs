use crate::interpreter::{
    gst::{GlobalSymbolTable, Printer, Reader},
    gstate::IR,
    interpret,
    native::load_prelude,
};
use parser::{pmod::PModule, utils::Input};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

/// Runs a whole module and returns what it printed, or the error message
pub(super) fn run(src: &'static str) -> Result<Vec<String>, String> {
    run_with_input(src, &[])
}

pub(super) fn run_with_input(src: &'static str, input: &[&str]) -> Result<Vec<String>, String> {
    run_in(src, input, ".")
}

pub(super) fn run_in(
    src: &'static str,
    input: &[&str],
    module_root: &str,
) -> Result<Vec<String>, String> {
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let queue: VecDeque<String> = input.iter().map(|s| s.to_string()).collect();
    let queue = Rc::new(RefCell::new(queue));
    let mut gst = load_prelude(GlobalSymbolTable::new())
        .with_module_root(module_root)
        .with_printer(Printer::new(move |s| sink.borrow_mut().push(s.to_string())))
        .with_reader(Reader::new(move |_| queue.borrow_mut().pop_front()));
    let module = match PModule::parse_program(Input::new(src)) {
        Ok((_, m)) => m,
        Err(e) => return Err(format!("parse: {e:?}")),
    };
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => return Err(format!("{e:?}")),
        };
    }
    Ok(out.take())
}

fn when(subject_decl: &str, branches: &str) -> &'static str {
    let src =
        format!("BEGIN MODULE T\n{subject_decl}\nWHEN foo THEN\n{branches}\nEND\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const LISTS: &str = r#"
  [] FOLLOWS INVOKE PRINT("empty"); END
  [x] FOLLOWS INVOKE PRINT("one"); END
  [x, y, ...xs] AND x == y FOLLOWS INVOKE PRINT("same"); END
  [x, y, ...xs] FOLLOWS INVOKE PRINT("many"); END
"#;

#[test]
fn list_branches() {
    assert_eq!(run(when("LET foo = [];", LISTS)).unwrap(), ["empty"]);
    assert_eq!(run(when("LET foo = [1];", LISTS)).unwrap(), ["one"]);
    assert_eq!(run(when("LET foo = [1, 2, 3];", LISTS)).unwrap(), ["many"]);
}

#[test]
fn guard_falls_through_to_the_next_branch() {
    assert_eq!(run(when("LET foo = [2, 2];", LISTS)).unwrap(), ["same"]);
    assert_eq!(run(when("LET foo = [2, 3];", LISTS)).unwrap(), ["many"]);
}

#[test]
fn too_short_list_is_no_match_not_an_error() {
    let b =
        r#"[x, y, ...xs] FOLLOWS INVOKE PRINT("long"); END _ FOLLOWS INVOKE PRINT("other"); END"#;
    assert_eq!(run(when("LET foo = [1];", b)).unwrap(), ["other"]);
}

#[test]
fn bindings_are_visible_in_the_body() {
    // the remainder is itself a list that can be matched again
    let b = r#"[x, ...xs] FOLLOWS INVOKE PRINT(x); WHEN xs THEN [y, ...ys] FOLLOWS INVOKE PRINT(y); END END END"#;
    assert_eq!(
        run(when(r#"LET foo = ["a", "b", "c"];"#, b)).unwrap(),
        ["a", "b"]
    );
}

#[test]
fn guard_must_be_a_bool() {
    let b = r#"x AND 1 FOLLOWS INVOKE PRINT("no"); END"#;
    assert!(run(when("LET foo = 1;", b)).is_err());
}

#[test]
fn literal_branches() {
    let b = r#"
      0 FOLLOWS INVOKE PRINT("zero"); END
      7 FOLLOWS INVOKE PRINT("seven"); END
      "Q" FOLLOWS INVOKE PRINT("q"); END
      TRUE FOLLOWS INVOKE PRINT("true"); END
      _ FOLLOWS INVOKE PRINT("other"); END
    "#;
    assert_eq!(run(when("LET foo = 0;", b)).unwrap(), ["zero"]);
    assert_eq!(run(when("LET foo = 7;", b)).unwrap(), ["seven"]);
    assert_eq!(run(when(r#"LET foo = "Q";"#, b)).unwrap(), ["q"]);
    assert_eq!(run(when("LET foo = TRUE;", b)).unwrap(), ["true"]);
    assert_eq!(run(when("LET foo = 8;", b)).unwrap(), ["other"]);
    // same text, different type: must not match
    assert_eq!(run(when(r#"LET foo = "0";"#, b)).unwrap(), ["other"]);
}

#[test]
fn tuple_branches_mix_literals_and_bindings() {
    let b = r#"
      (0, 0) FOLLOWS INVOKE PRINT("origin"); END
      (0, b) FOLLOWS INVOKE PRINT("y-axis " + show(b)); END
      (a, 0) FOLLOWS INVOKE PRINT("x-axis " + show(a)); END
      (a, b) FOLLOWS INVOKE PRINT("plane"); END
    "#;
    assert_eq!(run(when("LET foo = (0, 0);", b)).unwrap(), ["origin"]);
    assert_eq!(run(when("LET foo = (0, 5);", b)).unwrap(), ["y-axis 5"]);
    assert_eq!(run(when("LET foo = (4, 0);", b)).unwrap(), ["x-axis 4"]);
    assert_eq!(run(when("LET foo = (4, 5);", b)).unwrap(), ["plane"]);
}

#[test]
fn tuple_elements_are_evaluated_before_matching() {
    let b = r#"(2, a) FOLLOWS INVOKE PRINT("hit"); END _ FOLLOWS INVOKE PRINT("miss"); END"#;
    assert_eq!(run(when("LET foo = (1 + 1, 3);", b)).unwrap(), ["hit"]);
}

#[test]
fn nested_tuples() {
    let b = r#"(a, (0, c)) FOLLOWS INVOKE PRINT(a); INVOKE PRINT(c); END _ FOLLOWS INVOKE PRINT("miss"); END"#;
    assert_eq!(run(when("LET foo = (1, (0, 2));", b)).unwrap(), ["1", "2"]);
    assert_eq!(run(when("LET foo = (1, (9, 2));", b)).unwrap(), ["miss"]);
}

const OPT: &str = "ENUMS Opt Some(INT); Nothing; END";

#[test]
fn enum_branches_bind_payloads() {
    let b = r#"
      Opt.Some(0) FOLLOWS INVOKE PRINT("some zero"); END
      Opt.Some(n) AND n > 3 FOLLOWS INVOKE PRINT("big " + show(n)); END
      Opt.Some(n) FOLLOWS INVOKE PRINT("small " + show(n)); END
      Opt.Nothing FOLLOWS INVOKE PRINT("nothing"); END
    "#;
    let d = |v: &str| format!("{OPT}\nLET foo = {v};");
    let go = |v: &str| run(when(Box::leak(d(v).into_boxed_str()), b)).unwrap();
    assert_eq!(go("Opt.Some(0)"), ["some zero"]);
    assert_eq!(go("Opt.Some(9)"), ["big 9"]);
    assert_eq!(go("Opt.Some(2)"), ["small 2"]);
    assert_eq!(go("Opt.Nothing"), ["nothing"]);
}

#[test]
fn subject_can_be_any_expression() {
    let src = r#"BEGIN MODULE T
WHEN 1 + 2 THEN
  3 FOLLOWS INVOKE PRINT("three"); END
END
MODULE T END"#;
    assert_eq!(run(src).unwrap(), ["three"]);
}

#[test]
fn branch_scope_does_not_leak() {
    let b = r#"[x] FOLLOWS INVOKE PRINT("in"); END"#;
    let src = format!("{}\nINVOKE PRINT(x);", when("LET foo = [1];", b));
    // `x` only lives inside the branch
    let src = src
        .replace("\nMODULE T END", "")
        .replace("\nINVOKE PRINT(x);", "\nINVOKE PRINT(x);\nMODULE T END");
    assert!(run(Box::leak(src.into_boxed_str())).is_err());
}

use crate::interpreter::{
    eval_line,
    gst::{GlobalSymbolTable, Printer},
};
use std::{cell::RefCell, rc::Rc};

fn run(lines: &[&'static str]) -> (Vec<String>, Result<(), String>) {
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let mut gst = super::support::with_prelude(GlobalSymbolTable::new())
        .with_printer(Printer::new(move |s| sink.borrow_mut().push(s.to_string())));
    for line in lines {
        match eval_line(gst.clone(), line) {
            Ok((g, _)) => gst = g,
            Err(e) => return (out.take(), Err(e.message)),
        }
    }
    (out.take(), Ok(()))
}

#[test]
fn print_primitives() {
    let (out, res) = run(&[
        "INVOKE PRINT(5);",
        "INVOKE PRINT(TRUE);",
        "INVOKE PRINT(1.5);",
        r#"INVOKE PRINT("hi");"#,
    ]);
    assert_eq!(res, Ok(()));
    assert_eq!(out, vec!["5", "TRUE", "1.5", "hi"]);
}

#[test]
fn print_without_printable_is_an_error() {
    let (out, res) = run(&[
        "STRUCTURE Person WHERE DECL age : INT; END",
        "LET me = STRUCTURE Person WITH IMPL age = 24; END;",
        "INVOKE PRINT(me);",
    ]);
    assert!(res.is_err());
    assert!(out.is_empty());
}

#[test]
fn print_user_type() {
    let (out, res) = run(&[
        "STRUCTURE Person WHERE DECL age : INT; END",
        "Person KNOWS PRINTABLE WITH IMPL show(it) DOES RETURN \"a person\"; END END",
        "LET me = STRUCTURE Person WITH IMPL age = 24; END;",
        "INVOKE PRINT(me);",
    ]);
    assert_eq!(res, Ok(()));
    assert_eq!(out, vec!["a person"]);
}

#[test]
fn print_list() {
    let (out, res) = run(&["INVOKE PRINT([1, 2, 3]);", "INVOKE PRINT([]);"]);
    assert_eq!(res, Ok(()));
    assert_eq!(out, ["[1, 2, 3]", "[]"]);
}

#[test]
fn print_tuple_and_nested() {
    let (out, res) = run(&[
        r#"INVOKE PRINT((1, "a"));"#,
        "INVOKE PRINT([(1, 2), (3, 4)]);",
    ]);
    assert_eq!(res, Ok(()));
    assert_eq!(out, ["(1, a)", "[(1, 2), (3, 4)]"]);
}

#[test]
fn field_access_is_an_operand() {
    let (out, res) = run(&[
        "STRUCTURE P WHERE DECL x : INT; END",
        "LET a = STRUCTURE P WITH IMPL x = 2; END;",
        "INVOKE PRINT(a::x + a::x * 3);",
    ]);
    assert_eq!(res, Ok(()));
    assert_eq!(out, ["8"]);
}

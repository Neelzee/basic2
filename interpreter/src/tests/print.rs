use crate::interpreter::{
    eval_line,
    gst::{GlobalSymbolTable, Printer},
    native::load_prelude,
};
use std::{cell::RefCell, rc::Rc};

fn run(lines: &[&'static str]) -> (Vec<String>, Result<(), String>) {
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let mut gst = load_prelude(GlobalSymbolTable::new())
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
    let (out, res) = run(&["INVOKE PRINT(NIL);"]);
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

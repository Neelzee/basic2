use crate::interpreter::{
    gst::{GlobalSymbolTable, Printer},
    gstate::IR,
    interpret,
};
use parser::{pmod::PModule, utils::Input};
use std::{cell::RefCell, rc::Rc};

const PRELUDE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../prelude");

fn run(body: &str) -> Result<Vec<String>, String> {
    let src: &'static str =
        Box::leak(format!("BEGIN MODULE T\n{body}\nMODULE T END").into_boxed_str());
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let mut gst = GlobalSymbolTable::new()
        .with_module_root(PRELUDE_DIR)
        .with_printer(Printer::new(move |s| sink.borrow_mut().push(s.to_string())));
    let module = match PModule::parse_program(Input::new(src)) {
        Ok((_, module)) => module,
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

const OPERATOR_TAKES: &str = "IMPORT MODULE PRELUDE WITH
  TAKE FUNCTION PRINT;
  TAKE SKILL PRINTABLE;
  TAKE SKILL ADDITION;
  TAKE SKILL MULTIPLICATION;
  TAKE SKILL NOTEQUALITY;
  TAKE SKILL NEGATION;
END
";

#[test]
fn operators_work_once_their_skills_are_taken() {
    let out = run(&format!(
        "{OPERATOR_TAKES}INVOKE PRINT(1 + 2);\nINVOKE PRINT(\"a\" + \"b\");\nINVOKE PRINT(1.5 * 2.0);\nINVOKE PRINT(1 != 2);\nINVOKE PRINT(!TRUE);"
    ))
    .unwrap();
    assert_eq!(out, ["3", "ab", "3", "TRUE", "FALSE"]);
}

#[test]
fn importing_the_prelude_alone_does_not_bring_operators() {
    let error = run("IMPORT MODULE PRELUDE;\nLET a = 1 + 2;").unwrap_err();
    assert!(error.contains("TraitErrMissingDeclaration"), "{error}");
}

#[test]
fn an_operator_needs_its_own_skill_not_just_any() {
    let error =
        run("IMPORT MODULE PRELUDE WITH\n  TAKE SKILL ADDITION;\nEND\nLET a = 1 - 2;").unwrap_err();
    assert!(error.contains("TraitErrMissingDeclaration"), "{error}");
}

#[test]
fn print_needs_printable_taken_by_the_caller() {
    let error = run("IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\nEND\nINVOKE PRINT(1);")
        .unwrap_err();
    assert!(error.contains("GenericBoundNotMet"), "{error}");
}

#[test]
fn a_renamed_skill_still_satisfies_the_bound() {
    let out = run(
        "IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\n  DISGUISE SKILL PRINTABLE TO Show;\nEND\nINVOKE PRINT(1);",
    )
    .unwrap();
    assert_eq!(out, ["1"]);
}

#[test]
fn an_unrelated_skill_with_the_same_name_does_not_satisfy_the_bound() {
    let error = run(
        "SKILL PRINTABLE WHERE\n  DECL render(IT) : STR;\nEND\nIMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\nEND\nINVOKE PRINT(1);",
    )
    .unwrap_err();
    assert!(error.contains("GenericBoundNotMet"), "{error}");
}

#[test]
fn a_type_without_the_declared_skill_is_still_rejected() {
    let error = run(
        "IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\nEND\nENUMS Day\n  Mon;\nEND\nINVOKE PRINT(Day.Mon);",
    )
    .unwrap_err();
    assert!(error.contains("GenericBoundNotMet"), "{error}");
}

#[test]
fn lists_and_pairs_print_once_printable_is_taken() {
    let out = run(
        "IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\n  TAKE SKILL PRINTABLE;\nEND\nINVOKE PRINT([1, 2]);\nINVOKE PRINT((1, \"x\"));",
    )
    .unwrap();
    assert_eq!(out, ["[1, 2]", "(1, x)"]);
}

#[test]
fn skills_can_be_taken_from_the_prelude() {
    let out = run(
        "IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\n  TAKE SKILL LENGTH;\n  TAKE SKILL PRINTABLE;\nEND\nINVOKE PRINT(LENGTH(\"abc\"));\nENUMS Day\n  Mon;\nEND\nDay KNOWS PRINTABLE WITH\n  IMPL show(x) BY INSTINCT;\nEND\nINVOKE PRINT(Day.Mon);",
    )
    .unwrap();
    assert_eq!(out, ["3", "Day.Mon"]);
}

#[test]
fn nil_is_a_value_that_a_type_branch_can_match() {
    let out = run(
        "IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION WRITE;\nEND\nDECL describe(NIL) : NIL;\nIMPL describe(t = NIL) DOES\n  WHEN t THEN\n    IS NIL FOLLOWS\n      INVOKE WRITE(\"nil\");\n    END\n    _ FOLLOWS\n      INVOKE WRITE(\"other\");\n    END\n  END\nEND\nINVOKE describe();\nLET n = 1;\nWHEN n THEN\n  IS INT FOLLOWS\n    INVOKE WRITE(\"int\");\n  END\nEND",
    )
    .unwrap();
    assert_eq!(out, ["nil", "int"]);
}

#[test]
fn print_without_an_argument_writes_an_empty_string() {
    let out = run(
        "IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\n  TAKE SKILL PRINTABLE;\nEND\nINVOKE PRINT();\nINVOKE PRINT(NIL);",
    )
    .unwrap();
    assert_eq!(out, ["", ""]);
}

#[test]
fn print_without_an_argument_still_needs_printable_for_its_nil_default() {
    let error = run("IMPORT MODULE PRELUDE WITH\n  TAKE FUNCTION PRINT;\nEND\nINVOKE PRINT();")
        .unwrap_err();
    assert!(error.contains("GenericBoundNotMet"), "{error}");
}

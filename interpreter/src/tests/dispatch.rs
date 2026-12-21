use super::when::run;
use crate::{
    common::utils::infer_type,
    interpreter::{
        gst::GlobalSymbolTable,
        gstate::IR,
        interpret,
        native::load_prelude,
    },
};
use common::types::Type;
use parser::{pexpr::PExpr, pmod::PModule, utils::Input};

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

fn loaded(body: &str) -> GlobalSymbolTable<'static> {
    let (_, module) = PModule::parse_program(Input::new(prog(body))).unwrap();
    let mut gst = load_prelude(GlobalSymbolTable::new());
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => panic!("{e:?}"),
        };
    }
    gst
}

fn type_of(gst: &GlobalSymbolTable<'static>, expr: &'static str) -> Type<'static> {
    let (_, e) = PExpr::parse_expr(Input::new(expr)).unwrap();
    infer_type(gst, &e)
}

#[test]
fn operators_dispatch_on_the_value_of_a_call() {
    let out = run(prog(
        r#"INVOKE PRINT(!(equality(1, 2)));
INVOKE PRINT(show(1) + show(2));
INVOKE PRINT("n" + show(5));
INVOKE PRINT(!(1 == 2));"#,
    ))
    .unwrap();
    assert_eq!(out, ["TRUE", "12", "n5", "TRUE"]);
}

#[test]
fn undefined_variable_in_an_operation_is_an_error() {
    let err = run(prog("INVOKE PRINT(x + 1);")).unwrap_err();
    assert!(err.contains("UndefinedVariable"), "{err}");
}

#[test]
fn call_of_a_skill_method_has_the_methods_return_type() {
    let gst = loaded("");
    assert_eq!(type_of(&gst, "show(1)"), Type::str());
    assert_eq!(type_of(&gst, "equality(1, 2)"), Type::bool());
    assert_eq!(type_of(&gst, "addition(1, 2)"), Type::int());
    assert_eq!(type_of(&gst, "addition(1.5, 2.5)"), Type::float());
}

#[test]
fn call_of_a_function_has_its_declared_return_type() {
    let gst = loaded(
        r#"DECL double(INT) : INT;
IMPL double(n) RETURN n + n;
DECL label(INT) : STR;
IMPL label(n) RETURN show(n);
DECL id[T](T) : T;
IMPL id(t) RETURN t;"#,
    );
    assert_eq!(type_of(&gst, "double(2)"), Type::int());
    assert_eq!(type_of(&gst, "label(2)"), Type::str());
    assert_eq!(type_of(&gst, "id(TRUE)"), Type::bool());
}

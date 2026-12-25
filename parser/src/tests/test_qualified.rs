use crate::{
    pexpr::PExpr,
    pstmt::PStmt,
    utils::{Input, convert_error},
};
use common::ToB2;
use common::identifier::Reference;
use common::{
    spanned::Spanned,
    types::{MonoType, Type},
};

fn expr(src: &str) -> PExpr<'_> {
    let input = Input::new(src);
    let result = PExpr::parse_expr(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    let (rest, parsed) = result.unwrap();
    assert!(rest.is_empty(), "Remaining: {rest}");
    parsed
}

#[test]
fn qualified_function_call() {
    let PExpr::FunctionCall { ident, arguments } = expr("Foo<-area(3)") else {
        panic!("not a call");
    };
    assert_eq!(ident.node, "Foo<-area");
    assert_eq!(arguments.len(), 1);
}

#[test]
fn field_access_stays_a_field_access() {
    assert_eq!(
        expr("me::name"),
        PExpr::StructFieldAccessing {
            ident: Spanned::empty("me"),
            field: Spanned::empty("name"),
        }
    );
}

#[test]
fn multi_segment_module_path() {
    assert_eq!(
        expr("Outer<-Inner<-limit"),
        PExpr::Variable("Outer<-Inner<-limit")
    );
}

#[test]
fn field_of_a_module_variable() {
    assert_eq!(
        expr("Foo<-me::name"),
        PExpr::StructFieldAccessing {
            ident: Spanned::empty("Foo<-me"),
            field: Spanned::empty("name"),
        }
    );
}

#[test]
fn comparison_with_a_negative_number_is_not_a_module_path() {
    let parsed = expr("x<-1");
    assert!(matches!(parsed, PExpr::Op(_)), "{parsed:?}");
}

#[test]
fn qualified_enum() {
    let PExpr::Enum {
        ident, instance, ..
    } = expr("Foo<-Days.Monday")
    else {
        panic!("not an enum");
    };
    assert_eq!(ident.node, Reference::written("Foo<-Days"));
    assert_eq!(instance.node, "Monday");
}

#[test]
fn qualified_struct_literal() {
    let PExpr::Struct { ident, .. } = expr("STRUCTURE Foo<-Person WITH IMPL name = \"a\"; END")
    else {
        panic!("not a struct");
    };
    assert_eq!(ident.node, Reference::written("Foo<-Person"));
}

#[test]
fn qualified_type_annotation() {
    let input = Input::new("LET me: Foo<-Person = 1;");
    let (_, stmt) = PStmt::parse_statement(input).unwrap();
    let PStmt::Decl(decl) = stmt else {
        panic!("not a declaration");
    };
    let crate::pstmt::decls::Decl::VarDeclAss(var) = decl else {
        panic!("not a variable declaration");
    };
    assert_eq!(
        var.variable_type.unwrap().node,
        Type::Mono(MonoType::TypeVar(Spanned::empty("Foo<-Person")))
    );
}

#[test]
fn method_call_with_receiver() {
    let PExpr::MethodCall {
        ident,
        arguments,
        receiver,
        skill,
    } = expr("scale(2) ON me")
    else {
        panic!("not a method call");
    };
    assert_eq!(ident.node, "scale");
    assert_eq!(arguments.len(), 1);
    assert_eq!(receiver.node, PExpr::Variable("me"));
    assert!(skill.is_none());
}

#[test]
fn method_call_with_skill() {
    let PExpr::MethodCall { skill, .. } = expr("shout() ON me AS Foo<-Loud") else {
        panic!("not a method call");
    };
    assert_eq!(skill.unwrap().node, "Foo<-Loud");
}

#[test]
fn receiver_stops_before_an_operator() {
    let parsed = expr("scale(2) ON me + 1");
    assert!(matches!(parsed, PExpr::Op(_)), "{parsed:?}");
}

#[test]
fn method_call_roundtrips_through_to_b2() {
    let parsed = expr("scale(2) ON me AS Loud");
    assert_eq!(parsed.to_b2(), "scale(2) ON me AS Loud");
}

#[test]
fn invoke_statement_with_receiver() {
    let input = Input::new("INVOKE scale(2) ON me;");
    let (_, stmt) = PStmt::parse_statement(input).unwrap();
    assert!(matches!(stmt, PStmt::MethodInvocation { .. }), "{stmt:?}");
}

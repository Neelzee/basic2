use super::when::run;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn declared_generic_is_accepted() {
    let out = run(prog(
        r#"DECL first[T]([T]) : T;
INVOKE PRINT(1);"#,
    ))
    .unwrap();
    assert_eq!(out, ["1"]);
}

#[test]
fn undeclared_generic_is_an_unknown_type() {
    let err = run(prog("DECL first([T]) : T;")).unwrap_err();
    assert!(err.contains("UnknownType"), "{err}");
}

#[test]
fn unknown_parameter_type_is_an_unknown_type() {
    let err = run(prog("DECL area(Shape) : INT;")).unwrap_err();
    assert!(err.contains("UnknownType"), "{err}");
}

#[test]
fn generic_with_the_name_of_an_enum_is_rejected() {
    let err = run(prog(
        r#"ENUMS T One; END
DECL first[T]([T]) : T;"#,
    ))
    .unwrap_err();
    assert!(err.contains("GenericShadowsType"), "{err}");
}

#[test]
fn generic_next_to_an_enum_parameter_is_accepted() {
    run(prog(
        r#"ENUMS K One; END
DECL first[T]([T], K) : T;"#,
    ))
    .unwrap();
}

#[test]
fn struct_and_enum_names_resolve_in_signatures() {
    run(prog(
        r#"ENUMS Days Monday; END
STRUCTURE Point WHERE DECL x : INT; END
DECL f(Days, Point) : NIL;"#,
    ))
    .unwrap();
}

const MAYBE: &str = "ENUMS Maybe[T] Something(T); Nothing; END";

#[test]
fn applied_generic_enum_with_a_primitive_argument_is_accepted() {
    run(prog(&format!("{MAYBE}\nDECL f(Maybe[INT]) : NIL;"))).unwrap();
}

#[test]
fn applied_generic_enum_with_a_nested_argument_is_accepted() {
    run(prog(&format!(
        "{MAYBE}\nDECL f(Maybe[Maybe[[STR]]]) : NIL;"
    )))
    .unwrap();
}

#[test]
fn applied_generic_enum_with_a_declared_generic_argument_is_accepted() {
    run(prog(&format!("{MAYBE}\nDECL f[K](Maybe[K]) : K;"))).unwrap();
}

#[test]
fn unknown_type_inside_a_type_argument_is_an_unknown_type() {
    let err = run(prog(&format!("{MAYBE}\nDECL f(Maybe[Nope]) : NIL;"))).unwrap_err();
    assert!(err.contains("UnknownType"), "{err}");
}

#[test]
fn undeclared_generic_inside_a_type_argument_is_an_unknown_type() {
    let err = run(prog(&format!("{MAYBE}\nDECL f(Maybe[K]) : NIL;"))).unwrap_err();
    assert!(err.contains("UnknownType"), "{err}");
}

#[test]
fn applying_an_unknown_type_is_an_unknown_type() {
    let err = run(prog("DECL f(Nope[INT]) : NIL;")).unwrap_err();
    assert!(err.contains("UnknownType"), "{err}");
}

use crate::{pstmt::PStmt, utils::Input};
use common::{
    spanned::Spanned,
    types::{GenericArg, MonoType, Type},
};

fn generic(name: &'static str) -> Type<'static> {
    Type::generic(Spanned::empty(name))
}

fn var(name: &'static str) -> Type<'static> {
    Type::var(Spanned::empty(name))
}

fn list(inner: Type<'static>) -> Type<'static> {
    Type::list(Spanned::empty(inner))
}

fn parse(
    src: &'static str,
    parser: fn(Input<'static>) -> crate::utils::B2PResult<'static, PStmt<'static>>,
) -> PStmt<'static> {
    let (rest, stmt) = parser(Input::new(src)).expect("parses");
    assert_eq!(rest.to_string(), "");
    stmt
}

#[test]
fn declared_generic_is_bound_in_parameters_and_return_type() {
    let decl = parse(
        "DECL reverse[T]([T]) : [T];",
        PStmt::parse_function_declaration,
    )
    .as_decl()
    .and_then(|d| d.as_fn_decl())
    .unwrap();
    assert_eq!(decl.parameters[0].node, list(generic("T")));
    assert_eq!(decl.return_type.unwrap().node, list(generic("T")));
}

#[test]
fn names_outside_the_header_stay_unresolved() {
    let decl = parse(
        "DECL foo[T]([T], K) : [T];",
        PStmt::parse_function_declaration,
    )
    .as_decl()
    .and_then(|d| d.as_fn_decl())
    .unwrap();
    assert_eq!(decl.parameters[0].node, list(generic("T")));
    assert_eq!(decl.parameters[1].node, var("K"));
}

#[test]
fn undeclared_generic_stays_unresolved() {
    let decl = parse("DECL foo([T]) : T;", PStmt::parse_function_declaration)
        .as_decl()
        .and_then(|d| d.as_fn_decl())
        .unwrap();
    assert_eq!(decl.parameters[0].node, list(var("T")));
    assert_eq!(decl.return_type.unwrap().node, var("T"));
}

#[test]
fn generic_with_a_bound_is_bound() {
    let decl = parse(
        "DECL show[T KNOWS PRINTABLE](T) : NIL;",
        PStmt::parse_function_declaration,
    )
    .as_decl()
    .and_then(|d| d.as_fn_decl())
    .unwrap();
    assert_eq!(decl.parameters[0].node, generic("T"));
}

#[test]
fn enum_payloads_use_the_enums_generics() {
    let decl = parse(
        "ENUMS Maybe[T]\n  Something(T);\n  Other(K);\n  Nothing;\nEND",
        PStmt::parse_enum_declaration,
    )
    .as_decl()
    .and_then(|d| d.as_enum_decl())
    .unwrap();
    assert_eq!(decl.enumerations[0].1[0].node, generic("T"));
    assert_eq!(decl.enumerations[1].1[0].node, var("K"));
}

#[test]
fn struct_fields_use_the_structs_generics() {
    let decl = parse(
        "STRUCTURE Box[T] WHERE\n  DECL value : T;\n  DECL other : K;\nEND",
        PStmt::parse_struct_declaration,
    )
    .as_decl()
    .and_then(|d| d.as_struct_decl())
    .unwrap();
    let field = |name: &str| {
        decl.fields
            .iter()
            .find(|(k, _)| k.node == name)
            .unwrap()
            .1
            .node
            .clone()
    };
    assert_eq!(field("value"), generic("T"));
    assert_eq!(field("other"), var("K"));
}

#[test]
fn alias_body_uses_the_aliass_generics() {
    let decl = parse("ALIAS Pair[T] = (T, K);", PStmt::parse_type_alias)
        .as_decl()
        .and_then(|d| d.as_type_decl())
        .unwrap();
    assert_eq!(
        decl.b2_type.node,
        Type::tuple(Spanned::empty(generic("T")), Spanned::empty(var("K")))
    );
}

#[test]
fn skill_generics_apply_to_its_methods() {
    let decl = parse(
        "SKILL Mapper[T] WHERE\n  DECL map[K](IT, T) : K;\nEND",
        PStmt::parse_skill_decl,
    )
    .as_decl()
    .and_then(|d| d.as_trait_decl())
    .unwrap();
    let (_, _, parameters, return_type) = &decl.decls[0];
    assert_eq!(parameters[1].node, generic("T"));
    assert_eq!(return_type.as_ref().unwrap().node, generic("K"));
}

fn applied(name: &'static str, args: Vec<GenericArg<'static>>) -> Type<'static> {
    Type::Mono(MonoType::TypeVarGen {
        ident: Spanned::empty(common::identifier::Reference::written(name)),
        generics: args,
    })
}

fn arg(ty: Type<'static>) -> GenericArg<'static> {
    GenericArg::new(Spanned::empty(ty), None)
}

fn first_parameter(src: &'static str) -> Type<'static> {
    parse(src, PStmt::parse_function_declaration)
        .as_decl()
        .and_then(|d| d.as_fn_decl())
        .unwrap()
        .parameters[0]
        .node
        .clone()
}

#[test]
fn primitive_type_argument_is_a_type_not_a_name() {
    assert_eq!(
        first_parameter("DECL f(FOO[INT]) : NIL;"),
        applied("FOO", vec![arg(Type::int())])
    );
}

#[test]
fn list_type_argument_is_kept() {
    assert_eq!(
        first_parameter("DECL f(FOO[[INT]]) : NIL;"),
        applied("FOO", vec![arg(list(Type::int()))])
    );
}

#[test]
fn type_arguments_nest() {
    assert_eq!(
        first_parameter("DECL f(Maybe[Maybe[STR]]) : NIL;"),
        applied("Maybe", vec![arg(applied("Maybe", vec![arg(Type::str())]))])
    );
}

#[test]
fn type_arguments_are_separated_by_semicolons() {
    assert_eq!(
        first_parameter("DECL f(Result[INT; STR]) : NIL;"),
        applied("Result", vec![arg(Type::int()), arg(Type::str())])
    );
}

#[test]
fn declared_generic_is_bound_inside_nested_type_arguments() {
    assert_eq!(
        first_parameter("DECL f[T](Maybe[Maybe[T]]) : NIL;"),
        applied(
            "Maybe",
            vec![arg(applied("Maybe", vec![arg(generic("T"))]))]
        )
    );
}

#[test]
fn undeclared_name_inside_a_type_argument_stays_unresolved() {
    assert_eq!(
        first_parameter("DECL f[T](Maybe[K]) : NIL;"),
        applied("Maybe", vec![arg(var("K"))])
    );
}

#[test]
fn type_argument_keeps_its_bound() {
    assert_eq!(
        first_parameter("DECL f[T](Hopefully[T KNOWS EQUALITY]) : NIL;"),
        applied(
            "Hopefully",
            vec![GenericArg::new(
                Spanned::empty(generic("T")),
                Some(Spanned::empty("EQUALITY"))
            )]
        )
    );
}

use super::when::run;

struct Fixture(String);

impl Fixture {
    fn new(name: &str, body: &str) -> Self {
        let path = format!("{name}.b2");
        let src = format!("BEGIN MODULE {name}\n{body}\nMODULE {name} END");
        std::fs::write(&path, src).unwrap();
        Fixture(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

#[test]
fn total_import_is_reached_through_its_prefix() {
    let _m = Fixture::new("ImpTotal", r#"LET a = "A";"#);
    let out = run(prog("IMPORT MODULE ImpTotal;\nINVOKE PRINT(ImpTotal<-a);")).unwrap();
    assert_eq!(out, ["A"]);
}

#[test]
fn total_import_does_not_leak_unprefixed_names() {
    let _m = Fixture::new("ImpNoLeak", r#"LET a = "A";"#);
    let result = run(prog("IMPORT MODULE ImpNoLeak;\nINVOKE PRINT(a);"));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn rebranded_import_uses_the_new_prefix_only() {
    let _m = Fixture::new("ImpRebrand", r#"LET a = "A";"#);
    let out = run(prog(
        "IMPORT MODULE ImpRebrand REBRAND AS R;\nINVOKE PRINT(R<-a);",
    ))
    .unwrap();
    assert_eq!(out, ["A"]);
    let result = run(prog(
        "IMPORT MODULE ImpRebrand REBRAND AS R;\nINVOKE PRINT(ImpRebrand<-a);",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn module_function_can_call_its_own_helper() {
    let _m = Fixture::new(
        "ImpHelper",
        r#"DECL helper(INT) : INT;
IMPL helper(n) DOES
  RETURN n + 1;
END
DECL area(INT) : INT;
IMPL area(n) DOES
  RETURN helper(n) * 2;
END"#,
    );
    let out = run(prog(
        "IMPORT MODULE ImpHelper;\nINVOKE PRINT(ImpHelper<-area(3));",
    ))
    .unwrap();
    assert_eq!(out, ["8"]);
}

#[test]
fn module_function_prefers_its_own_helper_over_the_importers() {
    let _m = Fixture::new(
        "ImpShadow",
        r#"DECL helper(INT) : INT;
IMPL helper(n) DOES
  RETURN n + 1;
END
DECL area(INT) : INT;
IMPL area(n) DOES
  RETURN helper(n);
END"#,
    );
    let out = run(prog(
        r#"DECL helper(INT) : INT;
IMPL helper(n) DOES
  RETURN n + 100;
END
IMPORT MODULE ImpShadow;
INVOKE PRINT(ImpShadow<-area(1));
INVOKE PRINT(helper(1));"#,
    ))
    .unwrap();
    assert_eq!(out, ["2", "101"]);
}

#[test]
fn module_function_sees_its_own_globals_not_the_callers_locals() {
    let _m = Fixture::new(
        "ImpGlobals",
        r#"LET x = 1;
DECL get() : INT;
IMPL get() DOES
  RETURN x;
END"#,
    );
    let out = run(prog(
        r#"IMPORT MODULE ImpGlobals;
LET x = 100;
DO
  LET x = 200;
  INVOKE PRINT(ImpGlobals<-get());
END"#,
    ))
    .unwrap();
    assert_eq!(out, ["1"]);
}

#[test]
fn two_modules_can_declare_the_same_name() {
    let _a = Fixture::new("ImpSameA", r#"LET v = "a";"#);
    let _b = Fixture::new("ImpSameB", r#"LET v = "b";"#);
    let out = run(prog(
        "IMPORT MODULE ImpSameA;\nIMPORT MODULE ImpSameB;\nINVOKE PRINT(ImpSameA<-v);\nINVOKE PRINT(ImpSameB<-v);",
    ))
    .unwrap();
    assert_eq!(out, ["a", "b"]);
}

#[test]
fn import_in_a_block_is_gone_after_the_block() {
    let _m = Fixture::new("ImpGone", r#"LET a = "A";"#);
    let inside = run(prog(
        "DO\n  IMPORT MODULE ImpGone;\n  INVOKE PRINT(ImpGone<-a);\nEND",
    ))
    .unwrap();
    assert_eq!(inside, ["A"]);
    let after = run(prog(
        "DO\n  IMPORT MODULE ImpGone;\nEND\nINVOKE PRINT(ImpGone<-a);",
    ));
    assert!(after.is_err(), "{after:?}");
}

#[test]
fn qualified_call_is_gone_after_the_block_too() {
    let _m = Fixture::new(
        "ImpGoneCall",
        r#"DECL f(INT) : INT;
IMPL f(n) DOES
  RETURN n;
END"#,
    );
    let inside = run(prog(
        "DO\n  IMPORT MODULE ImpGoneCall;\n  INVOKE PRINT(ImpGoneCall<-f(1));\nEND",
    ))
    .unwrap();
    assert_eq!(inside, ["1"]);
    let after = run(prog(
        "DO\n  IMPORT MODULE ImpGoneCall;\nEND\nINVOKE PRINT(ImpGoneCall<-f(1));",
    ));
    assert!(after.is_err(), "{after:?}");
}

#[test]
fn locals_of_a_modules_top_level_blocks_do_not_escape() {
    let _m = Fixture::new("ImpLocals", "DO\n  LET inner = 1;\nEND\nLET outer = 2;");
    let out = run(prog(
        "IMPORT MODULE ImpLocals;\nINVOKE PRINT(ImpLocals<-outer);",
    ))
    .unwrap();
    assert_eq!(out, ["2"]);
    let result = run(prog(
        "IMPORT MODULE ImpLocals;\nINVOKE PRINT(ImpLocals<-inner);",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn module_is_loaded_once_however_often_it_is_imported() {
    let _m = Fixture::new("ImpOnce", r#"INVOKE PRINT("loaded");"#);
    let out = run(prog(
        "IMPORT MODULE ImpOnce;\nDO\n  IMPORT MODULE ImpOnce;\nEND\nDO\n  IMPORT MODULE ImpOnce REBRAND AS O;\nEND\nIMPORT MODULE ImpOnce REBRAND AS P;",
    ))
    .unwrap();
    assert_eq!(out, ["loaded"]);
}

#[test]
fn import_in_a_function_is_local_to_each_call() {
    let _m = Fixture::new("ImpInFn", r#"LET a = "A";"#);
    let out = run(prog(
        r#"DECL f() : STR;
IMPL f() DOES
  IMPORT MODULE ImpInFn;
  RETURN ImpInFn<-a;
END
INVOKE PRINT(f());
INVOKE PRINT(f());"#,
    ))
    .unwrap();
    assert_eq!(out, ["A", "A"]);
}

#[test]
fn take_variable_brings_it_in_unprefixed() {
    let _m = Fixture::new("ImpTakeVar", "LET a = 1;\nLET b = 2;");
    let out = run(prog(
        "IMPORT MODULE ImpTakeVar WITH\n  TAKE VARIABLE a;\nEND\nINVOKE PRINT(a);",
    ))
    .unwrap();
    assert_eq!(out, ["1"]);
    let result = run(prog(
        "IMPORT MODULE ImpTakeVar WITH\n  TAKE VARIABLE a;\nEND\nINVOKE PRINT(b);",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn disguise_variable_brings_it_in_under_the_new_name() {
    let _m = Fixture::new("ImpDisguiseVar", "LET nope = 7;");
    let out = run(prog(
        "IMPORT MODULE ImpDisguiseVar WITH\n  DISGUISE VARIABLE nope TO no_thanks;\nEND\nINVOKE PRINT(no_thanks);",
    ))
    .unwrap();
    assert_eq!(out, ["7"]);
    let result = run(prog(
        "IMPORT MODULE ImpDisguiseVar WITH\n  DISGUISE VARIABLE nope TO no_thanks;\nEND\nINVOKE PRINT(nope);",
    ));
    assert!(result.is_err(), "{result:?}");
}

const AREA: &str = r#"DECL helper(INT) : INT;
IMPL helper(n) DOES
  RETURN n + 1;
END
DECL area(INT) : INT;
IMPL area(n) DOES
  RETURN helper(n) * 2;
END"#;

#[test]
fn take_function_keeps_working_with_its_private_helper() {
    let _m = Fixture::new("ImpTakeFn", AREA);
    let out = run(prog(
        "IMPORT MODULE ImpTakeFn WITH\n  TAKE FUNCTION area;\nEND\nINVOKE PRINT(area(3));",
    ))
    .unwrap();
    assert_eq!(out, ["8"]);
    let result = run(prog(
        "IMPORT MODULE ImpTakeFn WITH\n  TAKE FUNCTION area;\nEND\nINVOKE PRINT(helper(3));",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn disguise_function_calls_through_the_new_name() {
    let _m = Fixture::new("ImpDisguiseFn", AREA);
    let out = run(prog(
        "IMPORT MODULE ImpDisguiseFn WITH\n  DISGUISE FUNCTION area TO surface;\nEND\nINVOKE PRINT(surface(3));",
    ))
    .unwrap();
    assert_eq!(out, ["8"]);
}

#[test]
fn take_function_still_checks_argument_types() {
    let _m = Fixture::new("ImpFnTypes", AREA);
    let result = run(prog(
        r#"IMPORT MODULE ImpFnTypes WITH
  TAKE FUNCTION area;
END
INVOKE PRINT(area("no"));"#,
    ));
    assert!(result.is_err(), "{result:?}");
}

const PERSON: &str = r#"STRUCTURE Person WHERE
  DECL name : STR;
END
LET founder = STRUCTURE Person WITH
  IMPL name = "Ada";
END;
DECL greet(Person) : STR;
IMPL greet(p) DOES
  RETURN p::name;
END"#;

#[test]
fn take_type_lets_the_importer_build_and_pass_values_of_it() {
    let _m = Fixture::new("ImpTakeType", PERSON);
    let out = run(prog(
        r#"IMPORT MODULE ImpTakeType WITH
  TAKE TYPE Person;
  TAKE FUNCTION greet;
END
LET me = STRUCTURE Person WITH
  IMPL name = "Grace";
END;
INVOKE PRINT(greet(me));"#,
    ))
    .unwrap();
    assert_eq!(out, ["Grace"]);
}

#[test]
fn values_made_inside_a_module_fit_the_taken_type() {
    let _m = Fixture::new("ImpValueFits", PERSON);
    let out = run(prog(
        r#"IMPORT MODULE ImpValueFits WITH
  TAKE TYPE Person;
  TAKE VARIABLE founder;
  TAKE FUNCTION greet;
END
LET same: Person = founder;
INVOKE PRINT(greet(same));"#,
    ))
    .unwrap();
    assert_eq!(out, ["Ada"]);
}

#[test]
fn disguised_type_is_the_same_type() {
    let _m = Fixture::new("ImpDisguiseType", PERSON);
    let out = run(prog(
        r#"IMPORT MODULE ImpDisguiseType WITH
  DISGUISE TYPE Person TO Human;
  TAKE VARIABLE founder;
  TAKE FUNCTION greet;
END
LET same: Human = founder;
INVOKE PRINT(greet(same));"#,
    ))
    .unwrap();
    assert_eq!(out, ["Ada"]);
}

#[test]
fn types_with_the_same_name_in_different_modules_are_different() {
    let _a = Fixture::new(
        "ImpTypeA",
        r#"STRUCTURE Person WHERE
  DECL name : STR;
END
LET one = STRUCTURE Person WITH
  IMPL name = "A";
END;"#,
    );
    let _b = Fixture::new(
        "ImpTypeB",
        r#"STRUCTURE Person WHERE
  DECL name : STR;
END
DECL name_of(Person) : STR;
IMPL name_of(p) DOES
  RETURN p::name;
END"#,
    );
    let result = run(prog(
        r#"IMPORT MODULE ImpTypeA WITH
  TAKE VARIABLE one;
END
IMPORT MODULE ImpTypeB WITH
  TAKE FUNCTION name_of;
END
INVOKE PRINT(name_of(one));"#,
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn qualified_type_and_struct_literal() {
    let _m = Fixture::new("ImpQualType", PERSON);
    let out = run(prog(
        r#"IMPORT MODULE ImpQualType;
LET me: ImpQualType<-Person = STRUCTURE ImpQualType<-Person WITH
  IMPL name = "Lin";
END;
INVOKE PRINT(ImpQualType<-greet(me));"#,
    ))
    .unwrap();
    assert_eq!(out, ["Lin"]);
}

#[test]
fn take_type_brings_enums_with_their_variants() {
    let _m = Fixture::new(
        "ImpEnum",
        r#"ENUMS Days
  Monday;
  Tuesday;
END"#,
    );
    let out = run(prog(
        r#"IMPORT MODULE ImpEnum WITH
  TAKE TYPE Days;
END
LET d: Days = Days.Tuesday;
INVOKE PRINT("ok");"#,
    ))
    .unwrap();
    assert_eq!(out, ["ok"]);
}

#[test]
fn qualified_enum() {
    let _m = Fixture::new(
        "ImpQualEnum",
        r#"ENUMS Days
  Monday;
  Tuesday;
END"#,
    );
    let out = run(prog(
        "IMPORT MODULE ImpQualEnum;\nLET d: ImpQualEnum<-Days = ImpQualEnum<-Days.Monday;\nINVOKE PRINT(\"ok\");",
    ))
    .unwrap();
    assert_eq!(out, ["ok"]);
}

#[test]
fn nested_import_reaches_through_a_modules_own_import() {
    let _inner = Fixture::new("ImpDeepInner", "LET limit = 42;\nLET other = 1;");
    let _outer = Fixture::new("ImpDeepOuter", "IMPORT MODULE ImpDeepInner;\nLET own = 5;");
    let out = run(prog(
        r#"IMPORT MODULE ImpDeepOuter WITH
  TAKE VARIABLE own;
  IMPORT MODULE ImpDeepInner WITH
    TAKE VARIABLE limit;
  END
END
INVOKE PRINT(own);
INVOKE PRINT(limit);"#,
    ))
    .unwrap();
    assert_eq!(out, ["5", "42"]);
    let result = run(prog(
        r#"IMPORT MODULE ImpDeepOuter WITH
  IMPORT MODULE ImpDeepInner WITH
    TAKE VARIABLE limit;
  END
END
INVOKE PRINT(other);"#,
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn nested_import_through_a_prefixed_path() {
    let _inner = Fixture::new("ImpPathInner", "LET limit = 42;");
    let _outer = Fixture::new("ImpPathOuter", "IMPORT MODULE ImpPathInner;");
    let out = run(prog(
        "IMPORT MODULE ImpPathOuter;\nINVOKE PRINT(ImpPathOuter<-ImpPathInner<-limit);",
    ))
    .unwrap();
    assert_eq!(out, ["42"]);
}

#[test]
fn take_module_brings_a_modules_import_in_as_a_prefix() {
    let _inner = Fixture::new("ImpModInner", "LET limit = 42;");
    let _outer = Fixture::new("ImpModOuter", "IMPORT MODULE ImpModInner;");
    let out = run(prog(
        r#"IMPORT MODULE ImpModOuter WITH
  DISGUISE MODULE ImpModInner TO Inner;
END
INVOKE PRINT(Inner<-limit);"#,
    ))
    .unwrap();
    assert_eq!(out, ["42"]);
}

#[test]
fn taking_something_missing_is_an_error() {
    let _m = Fixture::new("ImpMissingItem", "LET a = 1;");
    let result = run(prog(
        "IMPORT MODULE ImpMissingItem WITH\n  TAKE VARIABLE nope;\nEND",
    ));
    let error = result.unwrap_err();
    assert!(error.contains("ImpMissingItem"), "{error}");
}

#[test]
fn taking_the_wrong_kind_is_an_error() {
    let _m = Fixture::new("ImpWrongKind", "LET a = 1;");
    let result = run(prog(
        "IMPORT MODULE ImpWrongKind WITH\n  TAKE FUNCTION a;\nEND",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn taking_a_missing_nested_module_is_an_error() {
    let _m = Fixture::new("ImpNoNested", "LET a = 1;");
    let result = run(prog(
        "IMPORT MODULE ImpNoNested WITH\n  IMPORT MODULE Nowhere WITH\n    TAKE VARIABLE a;\n  END\nEND",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn circular_imports_terminate() {
    let _a = Fixture::new("ImpCycleA", "IMPORT MODULE ImpCycleB;\nLET a = 1;");
    let _b = Fixture::new("ImpCycleB", "IMPORT MODULE ImpCycleA;\nLET b = 2;");
    let out = run(prog(
        "IMPORT MODULE ImpCycleA;\nINVOKE PRINT(ImpCycleA<-a);\nINVOKE PRINT(ImpCycleA<-ImpCycleB<-b);",
    ))
    .unwrap();
    assert_eq!(out, ["1", "2"]);
}

#[test]
fn missing_module_is_an_error() {
    let result = run(prog("IMPORT MODULE ImpDoesNotExist;"));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn error_inside_a_module_names_the_module() {
    let _m = Fixture::new("ImpBroken", "LET a = missing;");
    let error = run(prog("IMPORT MODULE ImpBroken;")).unwrap_err();
    assert!(error.contains("Import"), "{error}");
}

#[test]
fn module_skill_can_be_taken_and_implemented_by_the_importer() {
    let _m = Fixture::new(
        "ImpSkill",
        r#"SKILL Loud WHERE
  DECL shout(IT) : STR;
END"#,
    );
    let out = run(prog(
        r#"IMPORT MODULE ImpSkill WITH
  TAKE SKILL Loud;
END
INT KNOWS Loud WITH
  IMPL shout(x) DOES
    RETURN "int";
  END
END
INVOKE PRINT(shout(1));"#,
    ))
    .unwrap();
    assert_eq!(out, ["int"]);
}

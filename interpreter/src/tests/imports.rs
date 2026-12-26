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

impl Fixture {
    fn exporting(name: &str, body: &str, items: &str) -> Self {
        let gives: String = items
            .split(';')
            .filter(|item| !item.is_empty())
            .map(|item| format!("  GIVE {item};\n"))
            .collect();
        Self::new(name, &format!("{body}\nEXPORT WITH\n{gives}END"))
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
    let _m = Fixture::exporting("ImpTotal", r#"LET a = "A";"#, "VARIABLE a");
    let out = run(prog("IMPORT MODULE ImpTotal;\nINVOKE PRINT(ImpTotal<-a);")).unwrap();
    assert_eq!(out, ["A"]);
}

#[test]
fn total_import_does_not_leak_unprefixed_names() {
    let _m = Fixture::exporting("ImpNoLeak", r#"LET a = "A";"#, "VARIABLE a");
    let result = run(prog("IMPORT MODULE ImpNoLeak;\nINVOKE PRINT(a);"));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn rebranded_import_uses_the_new_prefix_only() {
    let _m = Fixture::exporting("ImpRebrand", r#"LET a = "A";"#, "VARIABLE a");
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
    let _m = Fixture::exporting(
        "ImpHelper",
        r#"DECL helper(INT) : INT;
IMPL helper(n) DOES
  RETURN n + 1;
END
DECL area(INT) : INT;
IMPL area(n) DOES
  RETURN helper(n) * 2;
END"#,
        "FUNCTION area",
    );
    let out = run(prog(
        "IMPORT MODULE ImpHelper;\nINVOKE PRINT(ImpHelper<-area(3));",
    ))
    .unwrap();
    assert_eq!(out, ["8"]);
}

#[test]
fn module_function_prefers_its_own_helper_over_the_importers() {
    let _m = Fixture::exporting(
        "ImpShadow",
        r#"DECL helper(INT) : INT;
IMPL helper(n) DOES
  RETURN n + 1;
END
DECL area(INT) : INT;
IMPL area(n) DOES
  RETURN helper(n);
END"#,
        "FUNCTION area",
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
    let _m = Fixture::exporting(
        "ImpGlobals",
        r#"LET x = 1;
DECL get() : INT;
IMPL get() DOES
  RETURN x;
END"#,
        "FUNCTION get",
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
    let _a = Fixture::exporting("ImpSameA", r#"LET v = "a";"#, "VARIABLE v");
    let _b = Fixture::exporting("ImpSameB", r#"LET v = "b";"#, "VARIABLE v");
    let out = run(prog(
        "IMPORT MODULE ImpSameA;\nIMPORT MODULE ImpSameB;\nINVOKE PRINT(ImpSameA<-v);\nINVOKE PRINT(ImpSameB<-v);",
    ))
    .unwrap();
    assert_eq!(out, ["a", "b"]);
}

#[test]
fn import_in_a_block_is_gone_after_the_block() {
    let _m = Fixture::exporting("ImpGone", r#"LET a = "A";"#, "VARIABLE a");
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
    let _m = Fixture::exporting(
        "ImpGoneCall",
        r#"DECL f(INT) : INT;
IMPL f(n) DOES
  RETURN n;
END"#,
        "FUNCTION f",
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
    let _m = Fixture::exporting(
        "ImpLocals",
        "DO\n  LET inner = 1;\nEND\nLET outer = 2;",
        "VARIABLE outer",
    );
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
    let _m = Fixture::exporting("ImpOnce", r#"INVOKE PRINT("loaded");"#, "");
    let out = run(prog(
        "IMPORT MODULE ImpOnce;\nDO\n  IMPORT MODULE ImpOnce;\nEND\nDO\n  IMPORT MODULE ImpOnce REBRAND AS O;\nEND\nIMPORT MODULE ImpOnce REBRAND AS P;",
    ))
    .unwrap();
    assert_eq!(out, ["loaded"]);
}

#[test]
fn import_in_a_function_is_local_to_each_call() {
    let _m = Fixture::exporting("ImpInFn", r#"LET a = "A";"#, "VARIABLE a");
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
    let _m = Fixture::exporting(
        "ImpTakeVar",
        "LET a = 1;\nLET b = 2;",
        "VARIABLE a;VARIABLE b",
    );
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
    let _m = Fixture::exporting("ImpDisguiseVar", "LET nope = 7;", "VARIABLE nope");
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
    let _m = Fixture::exporting("ImpTakeFn", AREA, "FUNCTION area");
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
    let _m = Fixture::exporting("ImpDisguiseFn", AREA, "FUNCTION area");
    let out = run(prog(
        "IMPORT MODULE ImpDisguiseFn WITH\n  DISGUISE FUNCTION area TO surface;\nEND\nINVOKE PRINT(surface(3));",
    ))
    .unwrap();
    assert_eq!(out, ["8"]);
}

#[test]
fn take_function_still_checks_argument_types() {
    let _m = Fixture::exporting("ImpFnTypes", AREA, "FUNCTION area");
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
    let _m = Fixture::exporting("ImpTakeType", PERSON, "TYPE Person;FUNCTION greet");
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
    let _m = Fixture::exporting(
        "ImpValueFits",
        PERSON,
        "TYPE Person;VARIABLE founder;FUNCTION greet",
    );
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
    let _m = Fixture::exporting(
        "ImpDisguiseType",
        PERSON,
        "TYPE Person;VARIABLE founder;FUNCTION greet",
    );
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
    let _a = Fixture::exporting(
        "ImpTypeA",
        r#"STRUCTURE Person WHERE
  DECL name : STR;
END
LET one = STRUCTURE Person WITH
  IMPL name = "A";
END;"#,
        "TYPE Person;VARIABLE one",
    );
    let _b = Fixture::exporting(
        "ImpTypeB",
        r#"STRUCTURE Person WHERE
  DECL name : STR;
END
DECL name_of(Person) : STR;
IMPL name_of(p) DOES
  RETURN p::name;
END"#,
        "TYPE Person;FUNCTION name_of",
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
    let _m = Fixture::exporting("ImpQualType", PERSON, "TYPE Person;FUNCTION greet");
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
    let _m = Fixture::exporting(
        "ImpEnum",
        r#"ENUMS Days
  Monday;
  Tuesday;
END"#,
        "TYPE Days",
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
    let _m = Fixture::exporting(
        "ImpQualEnum",
        r#"ENUMS Days
  Monday;
  Tuesday;
END"#,
        "TYPE Days",
    );
    let out = run(prog(
        "IMPORT MODULE ImpQualEnum;\nLET d: ImpQualEnum<-Days = ImpQualEnum<-Days.Monday;\nINVOKE PRINT(\"ok\");",
    ))
    .unwrap();
    assert_eq!(out, ["ok"]);
}

#[test]
fn nested_import_reaches_through_a_modules_own_import() {
    let _inner = Fixture::exporting(
        "ImpDeepInner",
        "LET limit = 42;\nLET other = 1;",
        "VARIABLE limit;VARIABLE other",
    );
    let _outer = Fixture::exporting(
        "ImpDeepOuter",
        "IMPORT MODULE ImpDeepInner;\nLET own = 5;",
        "VARIABLE own;MODULE ImpDeepInner",
    );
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
    let _inner = Fixture::exporting("ImpPathInner", "LET limit = 42;", "VARIABLE limit");
    let _outer = Fixture::exporting(
        "ImpPathOuter",
        "IMPORT MODULE ImpPathInner;",
        "MODULE ImpPathInner",
    );
    let out = run(prog(
        "IMPORT MODULE ImpPathOuter;\nINVOKE PRINT(ImpPathOuter<-ImpPathInner<-limit);",
    ))
    .unwrap();
    assert_eq!(out, ["42"]);
}

#[test]
fn take_module_brings_a_modules_import_in_as_a_prefix() {
    let _inner = Fixture::exporting("ImpModInner", "LET limit = 42;", "VARIABLE limit");
    let _outer = Fixture::exporting(
        "ImpModOuter",
        "IMPORT MODULE ImpModInner;",
        "MODULE ImpModInner",
    );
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
    let _m = Fixture::exporting("ImpMissingItem", "LET a = 1;", "VARIABLE a");
    let result = run(prog(
        "IMPORT MODULE ImpMissingItem WITH\n  TAKE VARIABLE nope;\nEND",
    ));
    let error = result.unwrap_err();
    assert!(error.contains("ImpMissingItem"), "{error}");
}

#[test]
fn taking_the_wrong_kind_is_an_error() {
    let _m = Fixture::exporting("ImpWrongKind", "LET a = 1;", "VARIABLE a");
    let result = run(prog(
        "IMPORT MODULE ImpWrongKind WITH\n  TAKE FUNCTION a;\nEND",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn taking_a_missing_nested_module_is_an_error() {
    let _m = Fixture::exporting("ImpNoNested", "LET a = 1;", "VARIABLE a");
    let result = run(prog(
        "IMPORT MODULE ImpNoNested WITH\n  IMPORT MODULE Nowhere WITH\n    TAKE VARIABLE a;\n  END\nEND",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn circular_imports_terminate() {
    let _a = Fixture::exporting(
        "ImpCycleA",
        "IMPORT MODULE ImpCycleB;\nLET a = 1;",
        "VARIABLE a;MODULE ImpCycleB",
    );
    let _b = Fixture::exporting(
        "ImpCycleB",
        "IMPORT MODULE ImpCycleA;\nLET b = 2;",
        "VARIABLE b;MODULE ImpCycleA",
    );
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
    let _m = Fixture::exporting("ImpBroken", "LET a = missing;", "");
    let error = run(prog("IMPORT MODULE ImpBroken;")).unwrap_err();
    assert!(error.contains("Import"), "{error}");
}

#[test]
fn module_skill_can_be_taken_and_implemented_by_the_importer() {
    let _m = Fixture::exporting(
        "ImpSkill",
        r#"SKILL Loud WHERE
  DECL shout(IT) : STR;
END"#,
        "SKILL Loud",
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

#[test]
fn a_module_that_exports_nothing_exposes_nothing() {
    let _m = Fixture::new("ExpNothing", "LET a = 1;");
    let taken = run(prog(
        "IMPORT MODULE ExpNothing WITH\n  TAKE VARIABLE a;\nEND",
    ));
    assert!(taken.is_err(), "{taken:?}");
    let qualified = run(prog(
        "IMPORT MODULE ExpNothing;\nINVOKE PRINT(ExpNothing<-a);",
    ));
    assert!(qualified.is_err(), "{qualified:?}");
}

#[test]
fn export_before_the_declaration_still_exports_it() {
    let _m = Fixture::new(
        "ExpEarly",
        "EXPORT WITH\n  GIVE VARIABLE a;\nEND\nLET a = 5;",
    );
    let out = run(prog("IMPORT MODULE ExpEarly;\nINVOKE PRINT(ExpEarly<-a);")).unwrap();
    assert_eq!(out, ["5"]);
}

#[test]
fn export_blocks_stack_and_repeats_are_fine() {
    let _m = Fixture::new(
        "ExpStack",
        "LET a = 1;\nLET b = 2;\nEXPORT WITH\n  GIVE VARIABLE a;\n  GIVE VARIABLE a;\nEND\nEXPORT WITH\n  GIVE VARIABLE a;\n  GIVE VARIABLE b;\nEND",
    );
    let out = run(prog(
        "IMPORT MODULE ExpStack;\nINVOKE PRINT(ExpStack<-a);\nINVOKE PRINT(ExpStack<-b);",
    ))
    .unwrap();
    assert_eq!(out, ["1", "2"]);
}

#[test]
fn an_import_is_private_until_it_is_exported() {
    let _inner = Fixture::exporting("ExpInner", "LET v = 3;", "VARIABLE v");
    let _hidden = Fixture::new(
        "ExpHidden",
        "IMPORT MODULE ExpInner WITH\n  TAKE VARIABLE v;\nEND",
    );
    let result = run(prog(
        "IMPORT MODULE ExpHidden WITH\n  TAKE VARIABLE v;\nEND",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn an_exported_import_can_be_taken_from_the_reexporter() {
    let _inner = Fixture::exporting("ExpSource", "LET v = 3;", "VARIABLE v");
    let _shown = Fixture::exporting(
        "ExpShown",
        "IMPORT MODULE ExpSource WITH\n  TAKE VARIABLE v;\nEND",
        "VARIABLE v",
    );
    let out = run(prog(
        "IMPORT MODULE ExpShown WITH\n  TAKE VARIABLE v;\nEND\nINVOKE PRINT(v);",
    ))
    .unwrap();
    assert_eq!(out, ["3"]);
}

#[test]
fn a_module_can_implement_an_imported_declaration_and_export_both() {
    let _decl = Fixture::exporting("ExpDecl", "DECL size(INT) : INT;", "FUNCTION size");
    let _imp = Fixture::exporting(
        "ExpImpl",
        "IMPORT MODULE ExpDecl WITH\n  TAKE FUNCTION size;\nEND\nIMPL size(n) DOES\n  RETURN n * 10;\nEND",
        "FUNCTION size",
    );
    let out = run(prog(
        "IMPORT MODULE ExpImpl WITH\n  TAKE FUNCTION size;\nEND\nINVOKE PRINT(size(4));",
    ))
    .unwrap();
    assert_eq!(out, ["40"]);
}

#[test]
fn an_exported_declaration_without_an_implementation_cannot_be_called() {
    let _decl = Fixture::exporting("ExpBare", "DECL size(INT) : INT;", "FUNCTION size");
    let result = run(prog(
        "IMPORT MODULE ExpBare WITH\n  TAKE FUNCTION size;\nEND\nINVOKE PRINT(size(4));",
    ));
    let error = result.unwrap_err();
    assert!(error.contains("FnErrMissingImplementation"), "{error}");
}

#[test]
fn an_exported_function_does_not_export_the_types_it_mentions() {
    let _m = Fixture::exporting(
        "ExpTypeless",
        "STRUCTURE Box WHERE\n  DECL v : INT;\nEND\nLET boxed = STRUCTURE Box WITH\n  IMPL v = 1;\nEND;\nDECL unbox(Box) : INT;\nIMPL unbox(b) DOES\n  RETURN b::v;\nEND",
        "VARIABLE boxed;FUNCTION unbox",
    );
    let out = run(prog(
        "IMPORT MODULE ExpTypeless WITH\n  TAKE VARIABLE boxed;\n  TAKE FUNCTION unbox;\nEND\nINVOKE PRINT(unbox(boxed));",
    ))
    .unwrap();
    assert_eq!(out, ["1"]);
    let named = run(prog(
        "IMPORT MODULE ExpTypeless WITH\n  TAKE TYPE Box;\nEND",
    ));
    assert!(named.is_err(), "{named:?}");
}

#[test]
fn exporting_something_undeclared_is_an_error() {
    let _m = Fixture::exporting("ExpGhost", "LET a = 1;", "VARIABLE ghost");
    let error = run(prog("IMPORT MODULE ExpGhost;")).unwrap_err();
    assert!(error.contains("ExportMissingItem"), "{error}");
}

#[test]
fn exporting_the_wrong_kind_is_an_error() {
    let _m = Fixture::exporting("ExpWrongKind", "LET a = 1;", "FUNCTION a");
    let error = run(prog("IMPORT MODULE ExpWrongKind;")).unwrap_err();
    assert!(error.contains("ExportMissingItem"), "{error}");
}

#[test]
fn exporting_outside_a_module_is_an_error() {
    let error = run(prog("LET a = 1;\nEXPORT WITH\n  GIVE VARIABLE a;\nEND")).unwrap_err();
    assert!(error.contains("ExportOutsideModule"), "{error}");
}

#[test]
fn exporting_inside_a_block_of_a_module_is_an_error() {
    let _m = Fixture::new(
        "ExpInBlock",
        "LET a = 1;\nDO\n  EXPORT WITH\n    GIVE VARIABLE a;\n  END\nEND",
    );
    let error = run(prog("IMPORT MODULE ExpInBlock;")).unwrap_err();
    assert!(error.contains("ExportOutsideModule"), "{error}");
}

#[test]
fn an_exported_module_can_be_reached_by_path() {
    let _inner = Fixture::exporting("ExpPathIn", "LET v = 8;", "VARIABLE v");
    let _hidden = Fixture::new("ExpPathHidden", "IMPORT MODULE ExpPathIn;");
    let _shown = Fixture::exporting(
        "ExpPathShown",
        "IMPORT MODULE ExpPathIn;",
        "MODULE ExpPathIn",
    );
    let hidden = run(prog(
        "IMPORT MODULE ExpPathHidden;\nINVOKE PRINT(ExpPathHidden<-ExpPathIn<-v);",
    ));
    assert!(hidden.is_err(), "{hidden:?}");
    let shown = run(prog(
        "IMPORT MODULE ExpPathShown;\nINVOKE PRINT(ExpPathShown<-ExpPathIn<-v);",
    ))
    .unwrap();
    assert_eq!(shown, ["8"]);
}

#[test]
fn greedy_import_takes_every_export_without_a_prefix() {
    let _m = Fixture::exporting(
        "ImpGreedy",
        r#"LET a = "A";
DECL twice(INT) : INT;
IMPL twice(n) DOES
  RETURN n * 2;
END"#,
        "VARIABLE a;FUNCTION twice",
    );
    let out = run(prog(
        "IMPORT MODULE ImpGreedy GREEDILY;\nINVOKE PRINT(a);\nINVOKE PRINT(twice(4));",
    ))
    .unwrap();
    assert_eq!(out, ["A", "8"]);
}

#[test]
fn greedy_import_leaves_unexported_names_behind() {
    let _m = Fixture::exporting(
        "ImpGreedyPrivate",
        r#"LET shown = 1;
LET hidden = 2;"#,
        "VARIABLE shown",
    );
    let result = run(prog(
        "IMPORT MODULE ImpGreedyPrivate GREEDILY;\nINVOKE PRINT(hidden);",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn greedy_import_does_not_bind_a_prefix() {
    let _m = Fixture::exporting("ImpGreedyBare", r#"LET a = "A";"#, "VARIABLE a");
    let result = run(prog(
        "IMPORT MODULE ImpGreedyBare GREEDILY;\nINVOKE PRINT(ImpGreedyBare<-a);",
    ));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn greedy_import_of_a_missing_module_fails() {
    let result = run(prog("IMPORT MODULE ImpGreedyMissing GREEDILY;"));
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn greedy_import_inside_a_partial_import_takes_the_inner_modules_exports() {
    let _inner = Fixture::exporting("ImpGreedyIn", "LET v = 8;", "VARIABLE v");
    let _outer = Fixture::exporting(
        "ImpGreedyOut",
        "IMPORT MODULE ImpGreedyIn;",
        "MODULE ImpGreedyIn",
    );
    let out = run(prog(
        "IMPORT MODULE ImpGreedyOut WITH\n  IMPORT MODULE ImpGreedyIn GREEDILY;\nEND\nINVOKE PRINT(v);",
    ))
    .unwrap();
    assert_eq!(out, ["8"]);
}

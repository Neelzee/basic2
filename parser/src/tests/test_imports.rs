use crate::{
    pstmt::{Export, ExportItem, Import, ImportItem, ImportKind, PStmt},
    utils::{Input, convert_error},
};
use common::spanned::Spanned;
use rstest::rstest;

fn id(s: &str) -> Spanned<&str> {
    Spanned::empty(s)
}

fn item(kind: ImportKind, name: &'static str) -> ImportItem<'static> {
    ImportItem::Item {
        kind,
        name: id(name),
        rename: None,
    }
}

fn disguised(kind: ImportKind, name: &'static str, to: &'static str) -> ImportItem<'static> {
    ImportItem::Item {
        kind,
        name: id(name),
        rename: Some(id(to)),
    }
}

fn partial(module: &'static str, items: Vec<ImportItem<'static>>) -> ImportItem<'static> {
    ImportItem::Nested(Import::Partial {
        module: id(module),
        items,
    })
}

fn parse(src: &str) -> PStmt<'_> {
    let input = Input::new(src);
    let result = PStmt::parse_statement(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    let (rest, stmt) = result.unwrap();
    assert!(rest.is_empty(), "Remaining: {rest}");
    stmt
}

#[test]
fn total_import() {
    assert_eq!(
        parse("IMPORT MODULE Foo;"),
        PStmt::Import(Import::Total {
            module: id("Foo"),
            rename: None
        })
    );
}

#[test]
fn total_import_with_rename() {
    assert_eq!(
        parse("IMPORT MODULE Foo REBRAND AS Bar;"),
        PStmt::Import(Import::Total {
            module: id("Foo"),
            rename: Some(id("Bar"))
        })
    );
}

#[test]
fn empty_partial_import() {
    assert_eq!(
        parse("IMPORT MODULE Foo WITH END"),
        PStmt::Import(Import::Partial {
            module: id("Foo"),
            items: vec![]
        })
    );
}

#[test]
fn partial_import_with_every_kind() {
    let src = "IMPORT MODULE Foo WITH
  TAKE VARIABLE a;
  TAKE FUNCTION b;
  TAKE TYPE C;
  TAKE SKILL D;
  TAKE MODULE E;
END";
    assert_eq!(
        parse(src),
        PStmt::Import(Import::Partial {
            module: id("Foo"),
            items: vec![
                item(ImportKind::Variable, "a"),
                item(ImportKind::Function, "b"),
                item(ImportKind::Type, "C"),
                item(ImportKind::Skill, "D"),
                item(ImportKind::Module, "E"),
            ]
        })
    );
}

#[test]
fn partial_import_with_disguise() {
    let src = "IMPORT MODULE Foo WITH
  TAKE TYPE Person;
  DISGUISE VARIABLE nope TO no_thanks;
  DISGUISE FUNCTION area TO surface;
  DISGUISE MODULE Util TO U;
END";
    assert_eq!(
        parse(src),
        PStmt::Import(Import::Partial {
            module: id("Foo"),
            items: vec![
                item(ImportKind::Type, "Person"),
                disguised(ImportKind::Variable, "nope", "no_thanks"),
                disguised(ImportKind::Function, "area", "surface"),
                disguised(ImportKind::Module, "Util", "U"),
            ]
        })
    );
}

#[test]
fn nested_import_three_levels_deep() {
    let src = "IMPORT MODULE Foo WITH
  TAKE TYPE Person;
  IMPORT MODULE Bar WITH
    TAKE VARIABLE limit;
    IMPORT MODULE Baz WITH
      TAKE TYPE Days;
    END
  END
END";
    assert_eq!(
        parse(src),
        PStmt::Import(Import::Partial {
            module: id("Foo"),
            items: vec![
                item(ImportKind::Type, "Person"),
                partial(
                    "Bar",
                    vec![
                        item(ImportKind::Variable, "limit"),
                        partial("Baz", vec![item(ImportKind::Type, "Days")]),
                    ]
                ),
            ]
        })
    );
}

#[test]
fn nested_total_import_inside_a_block() {
    let src = "IMPORT MODULE Foo WITH
  IMPORT MODULE Bar REBRAND AS B;
END";
    assert_eq!(
        parse(src),
        PStmt::Import(Import::Partial {
            module: id("Foo"),
            items: vec![ImportItem::Nested(Import::Total {
                module: id("Bar"),
                rename: Some(id("B"))
            })]
        })
    );
}

#[test]
fn import_followed_by_another_statement() {
    let input = Input::new("IMPORT MODULE Foo; LET x = 1;");
    let (rest, _) = PStmt::parse_statement(input).unwrap();
    assert_eq!(*rest, " LET x = 1;");
}

#[test]
fn module_accessors() {
    let PStmt::Import(import) = parse("IMPORT MODULE Foo REBRAND AS Bar;") else {
        panic!("not an import");
    };
    assert_eq!(import.module(), "Foo");
    assert_eq!(import.path(), "Foo.b2");
}

#[rstest]
#[case::missing_end_stmt("IMPORT MODULE Foo")]
#[case::missing_module_kw("IMPORT Foo;")]
#[case::glued_module_kw("IMPORT MODULEFoo;")]
#[case::rename_without_as("IMPORT MODULE Foo REBRAND Bar;")]
#[case::unterminated_block("IMPORT MODULE Foo WITH TAKE VARIABLE a;")]
#[case::unterminated_nested_block(
    "IMPORT MODULE Foo WITH IMPORT MODULE Bar WITH TAKE VARIABLE a; END"
)]
#[case::take_without_kind("IMPORT MODULE Foo WITH TAKE a; END")]
#[case::take_without_end_stmt("IMPORT MODULE Foo WITH TAKE VARIABLE a END")]
#[case::unknown_kind("IMPORT MODULE Foo WITH TAKE STRUCTURE a; END")]
#[case::disguise_without_to("IMPORT MODULE Foo WITH DISGUISE VARIABLE a b; END")]
#[case::disguise_glued_to("IMPORT MODULE Foo WITH DISGUISE VARIABLE a TOb; END")]
#[case::glued_with("IMPORT MODULE Foo WITHTAKE VARIABLE a; END")]
#[case::old_use_keyword("USE Foo;")]
fn invalid_imports_do_not_parse_fully(#[case] src: &str) {
    let result = PStmt::parse_statement(Input::new(src));
    match result {
        Err(_) => {}
        Ok((rest, stmt)) => assert!(
            !matches!(stmt, PStmt::Import(_)) || !rest.is_empty(),
            "parsed {stmt:?}"
        ),
    }
}

fn given(kind: ImportKind, name: &'static str) -> ExportItem<'static> {
    ExportItem {
        kind,
        name: id(name),
    }
}

#[test]
fn export_block() {
    assert_eq!(
        parse(
            "EXPORT WITH\n  GIVE FUNCTION area;\n  GIVE TYPE Person;\n  GIVE MODULE Geometry;\nEND"
        ),
        PStmt::Export(Export {
            items: vec![
                given(ImportKind::Function, "area"),
                given(ImportKind::Type, "Person"),
                given(ImportKind::Module, "Geometry"),
            ],
        })
    );
}

#[test]
fn empty_export_block() {
    assert_eq!(
        parse("EXPORT WITH\nEND"),
        PStmt::Export(Export { items: vec![] })
    );
}

#[test]
fn export_requires_the_with_block() {
    assert!(PStmt::parse_statement(Input::new("EXPORT FUNCTION area;")).is_err());
}

#[test]
fn a_variable_named_like_the_export_keyword_is_still_a_variable() {
    assert!(matches!(
        parse("EXPORTED = 3;"),
        PStmt::VariableReassignment { .. }
    ));
}

#[test]
fn greedy_import() {
    assert_eq!(
        parse("IMPORT MODULE Foo GREEDILY;"),
        PStmt::Import(Import::Greedy { module: id("Foo") })
    );
}

#[test]
fn greedy_import_of_a_qualified_module() {
    assert_eq!(
        parse("IMPORT MODULE Foo<-Bar GREEDILY;"),
        PStmt::Import(Import::Greedy {
            module: id("Foo<-Bar")
        })
    );
}

#[test]
fn greedy_import_nested_in_a_partial_import() {
    assert_eq!(
        parse("IMPORT MODULE Foo WITH IMPORT MODULE Bar GREEDILY; END"),
        PStmt::Import(Import::Partial {
            module: id("Foo"),
            items: vec![ImportItem::Nested(Import::Greedy { module: id("Bar") })],
        })
    );
}

#[test]
fn greedy_import_needs_its_semicolon() {
    assert!(PStmt::parse_statement(Input::new("IMPORT MODULE Foo GREEDILY")).is_err());
}

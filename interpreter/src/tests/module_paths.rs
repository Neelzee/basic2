use super::when::run_in;
use std::path::PathBuf;

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("b2-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, body) in files {
            let module = path.trim_end_matches(".b2").rsplit('/').next().unwrap();
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let src = format!("BEGIN MODULE {module}\n{body}\nMODULE {module} END");
            std::fs::write(file, src).unwrap();
        }
        Tree(root)
    }

    fn run(&self, body: &str) -> Result<Vec<String>, String> {
        let src = format!("BEGIN MODULE T\nNATIVE DECL WRITE(STR) : NIL;\n{body}\nMODULE T END");
        run_in(
            Box::leak(src.into_boxed_str()),
            &[],
            self.0.to_str().unwrap(),
        )
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const UTIL: (&str, &str) = (
    "Util.b2",
    "LET v = \"util\";\nEXPORT WITH\n  GIVE VARIABLE v;\nEND",
);

#[test]
fn a_child_reaches_its_owners_directory_through_parent() {
    let tree = Tree::new(
        "parent",
        &[
            UTIL,
            (
                "Top.b2",
                "IMPORT MODULE Top<-Kid;\nEXPORT WITH\n  GIVE MODULE Top<-Kid;\nEND",
            ),
            (
                "Top/Kid.b2",
                "IMPORT MODULE PARENT<-Util;\nLET got = Util<-v;\nEXPORT WITH\n  GIVE VARIABLE got;\nEND",
            ),
        ],
    );
    let out = tree
        .run("IMPORT MODULE Top WITH\n  TAKE MODULE Kid;\nEND\nINVOKE WRITE(Kid<-got);")
        .unwrap();
    assert_eq!(out, ["util"]);
}

#[test]
fn siblings_in_a_child_directory_reach_each_other_by_name() {
    let tree = Tree::new(
        "siblings",
        &[
            (
                "Top.b2",
                "IMPORT MODULE Top<-Kid;\nEXPORT WITH\n  GIVE MODULE Top<-Kid;\nEND",
            ),
            (
                "Top/Kid.b2",
                "IMPORT MODULE Twin;\nLET got = Twin<-v;\nEXPORT WITH\n  GIVE VARIABLE got;\nEND",
            ),
            (
                "Top/Twin.b2",
                "LET v = \"twin\";\nEXPORT WITH\n  GIVE VARIABLE v;\nEND",
            ),
        ],
    );
    let out = tree
        .run("IMPORT MODULE Top WITH\n  TAKE MODULE Kid;\nEND\nINVOKE WRITE(Kid<-got);")
        .unwrap();
    assert_eq!(out, ["twin"]);
}

#[test]
fn a_bare_name_does_not_climb_out_of_the_child_directory() {
    let tree = Tree::new(
        "bare",
        &[
            UTIL,
            ("Top.b2", "IMPORT MODULE Top<-Kid;"),
            ("Top/Kid.b2", "IMPORT MODULE Util;"),
        ],
    );
    let error = tree.run("IMPORT MODULE Top;").unwrap_err();
    assert!(error.contains("IOError"), "{error}");
}

#[test]
fn parent_is_unreachable_from_a_top_level_module() {
    let tree = Tree::new(
        "toplevel",
        &[UTIL, ("Top.b2", "IMPORT MODULE PARENT<-Util;")],
    );
    let error = tree.run("IMPORT MODULE Top;").unwrap_err();
    assert!(error.contains("ImportUnreachable"), "{error}");
}

#[test]
fn parent_cannot_be_stacked() {
    let tree = Tree::new(
        "stacked",
        &[
            UTIL,
            ("Top.b2", "IMPORT MODULE Top<-Kid;"),
            ("Top/Kid.b2", "IMPORT MODULE PARENT<-PARENT<-Util;"),
        ],
    );
    let error = tree.run("IMPORT MODULE Top;").unwrap_err();
    assert!(error.contains("ImportUnreachable"), "{error}");
}

#[test]
fn only_the_owner_reaches_into_its_directory() {
    let tree = Tree::new(
        "owner",
        &[
            ("Top.b2", "LET a = 1;"),
            ("Top/Kid.b2", "LET b = 2;"),
            ("Other.b2", "IMPORT MODULE Top<-Kid;"),
        ],
    );
    let error = tree.run("IMPORT MODULE Top<-Kid;").unwrap_err();
    assert!(error.contains("ImportUnreachable"), "{error}");
    let error = tree.run("IMPORT MODULE Other;").unwrap_err();
    assert!(error.contains("ImportUnreachable"), "{error}");
}

#[test]
fn modules_with_the_same_name_in_different_directories_are_distinct() {
    let tree = Tree::new(
        "samename",
        &[
            (
                "Name.b2",
                "LET v = \"root\";\nEXPORT WITH\n  GIVE VARIABLE v;\nEND",
            ),
            (
                "Top.b2",
                "IMPORT MODULE Name;\nIMPORT MODULE Top<-Name REBRAND AS Inner;\nLET a = Name<-v;\nLET b = Inner<-v;\nEXPORT WITH\n  GIVE VARIABLE a;\n  GIVE VARIABLE b;\nEND",
            ),
            (
                "Top/Name.b2",
                "LET v = \"child\";\nEXPORT WITH\n  GIVE VARIABLE v;\nEND",
            ),
        ],
    );
    let out = tree
        .run("IMPORT MODULE Top WITH\n  TAKE VARIABLE a;\n  TAKE VARIABLE b;\nEND\nINVOKE WRITE(a);\nINVOKE WRITE(b);")
        .unwrap();
    assert_eq!(out, ["root", "child"]);
}

#[test]
fn a_child_module_is_loaded_once() {
    let tree = Tree::new(
        "once",
        &[
            ("Top.b2", "IMPORT MODULE Top<-Kid;\nIMPORT MODULE Top<-Kid;"),
            (
                "Top/Kid.b2",
                "NATIVE DECL WRITE(STR) : NIL;\nINVOKE WRITE(\"loaded\");",
            ),
        ],
    );
    let out = tree.run("IMPORT MODULE Top;").unwrap();
    assert_eq!(out, ["loaded"]);
}

#[test]
fn giving_a_module_path_that_is_not_a_module_is_rejected() {
    let tree = Tree::new(
        "givepath",
        &[(
            "Top.b2",
            "LET a = 1;\nEXPORT WITH\n  GIVE VARIABLE X<-a;\nEND",
        )],
    );
    let error = tree.run("IMPORT MODULE Top;").unwrap_err();
    assert!(error.contains("ParseError"), "{error}");
}

#[test]
fn modules_can_come_from_memory_with_the_same_path_rules() {
    use crate::interpreter::{
        gst::{GlobalSymbolTable, Printer},
        gstate::IR,
        interpret,
        module_source::MemorySource,
    };
    use parser::{pmod::PModule, utils::Input};
    use std::{cell::RefCell, rc::Rc};

    let source = MemorySource::new()
        .with_file(
            "/virtual/Util.b2",
            "BEGIN MODULE Util\nLET v = \"util\";\nEXPORT WITH\n  GIVE VARIABLE v;\nEND\nMODULE Util END",
        )
        .with_file(
            "/virtual/Top.b2",
            "BEGIN MODULE Top\nIMPORT MODULE Top<-Kid;\nEXPORT WITH\n  GIVE MODULE Top<-Kid;\nEND\nMODULE Top END",
        )
        .with_file(
            "/virtual/Top/Kid.b2",
            "BEGIN MODULE Kid\nIMPORT MODULE PARENT<-Util;\nLET got = Util<-v;\nEXPORT WITH\n  GIVE VARIABLE got;\nEND\nMODULE Kid END",
        );
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let mut gst = GlobalSymbolTable::new()
        .with_module_source(source)
        .with_module_root("/virtual")
        .with_printer(Printer::new(move |s| sink.borrow_mut().push(s.to_string())));
    let src = "BEGIN MODULE T\nNATIVE DECL WRITE(STR) : NIL;\nIMPORT MODULE Top WITH\n  TAKE MODULE Kid;\nEND\nINVOKE WRITE(Kid<-got);\nMODULE T END";
    let module = PModule::parse_program(Input::new(src)).unwrap().1;
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => panic!("{e:?}"),
        };
    }
    assert_eq!(out.take(), ["util"]);
}

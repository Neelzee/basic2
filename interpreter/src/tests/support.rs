use crate::interpreter::{gst::GlobalSymbolTable, gstate::IR, interpret};
use parser::{pmod::PModule, utils::Input};

const PRELUDE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../prelude");

const SKILLS: [&str; 17] = [
    "ADDITION",
    "SUBTRACTION",
    "MULTIPLICATION",
    "DIVISION",
    "POW",
    "MODULO",
    "NEGATION",
    "LOGICAND",
    "LOGICOR",
    "GREATER",
    "LESS",
    "EQUALITY",
    "NOTEQUALITY",
    "GREATEREQUAL",
    "LESSEQUAL",
    "LENGTH",
    "PRINTABLE",
];

const FUNCTIONS: [&str; 5] = ["WRITE", "INPUT", "PARSE_INT", "APPEND", "PRINT"];

pub(super) fn with_prelude<'a>(mut gst: GlobalSymbolTable<'a>) -> GlobalSymbolTable<'a> {
    let previous_root = gst.module_root().to_path_buf();
    let takes: String = SKILLS
        .iter()
        .map(|name| format!("  TAKE SKILL {name};\n"))
        .chain(
            FUNCTIONS
                .iter()
                .map(|name| format!("  TAKE FUNCTION {name};\n")),
        )
        .chain(["  TAKE TYPE Hopefully;\n".to_string()])
        .collect();
    let src: &'static str = Box::leak(
        format!(
            "BEGIN MODULE Implicit\nIMPORT MODULE PRELUDE WITH\n{takes}END\nMODULE Implicit END"
        )
        .into_boxed_str(),
    );
    gst = gst.with_module_root(PRELUDE_DIR);
    let module = match PModule::parse_program(Input::new(src)) {
        Ok((_, module)) => module,
        Err(e) => panic!("The prelude import does not parse: {e:?}"),
    };
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => panic!("The prelude does not run: {e:?}"),
        };
    }
    gst.with_module_root(previous_root)
}

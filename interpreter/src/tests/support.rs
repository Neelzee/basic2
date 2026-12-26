use crate::interpreter::{gst::GlobalSymbolTable, gstate::IR, interpret};
use parser::{pmod::PModule, utils::Input};

const PRELUDE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../prelude");

pub(super) fn with_prelude<'a>(mut gst: GlobalSymbolTable<'a>) -> GlobalSymbolTable<'a> {
    let previous_root = gst.module_root().to_path_buf();
    let src: &'static str =
        "BEGIN MODULE Implicit\nIMPORT MODULE PRELUDE GREEDILY;\nMODULE Implicit END";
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

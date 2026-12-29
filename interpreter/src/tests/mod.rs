use std::{cell::RefCell, rc::Rc};

use parser::{pmod::PModule, utils::Input};

use crate::interpreter::{gst::{GlobalSymbolTable, Printer}, gstate::IR, interpret};

mod assets;
mod basic_examples;
mod calls;
mod dispatch;
mod enums;
mod fn_values;
mod generics;
mod impl_bounds;
mod import_assets;
mod imports;
mod input;
mod len;
mod methods;
mod module_paths;
mod prelude;
mod print;
mod reassign;
mod scopes;
mod scoping;
mod skills;
mod stackoverflow;
mod support;
mod types;
mod values;
mod when;
mod lib_test;

pub fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const PRELUDE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../lib");

pub fn run(body: &str) -> Result<Vec<String>, String> {
    let src: &'static str =
        Box::leak(format!("BEGIN MODULE T\n{body}\nMODULE T END").into_boxed_str());
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let mut gst = GlobalSymbolTable::new()
        .with_module_root(PRELUDE_DIR)
        .with_printer(Printer::new(move |s| sink.borrow_mut().push(s.to_string())));
    let module = match PModule::parse_program(Input::new(src)) {
        Ok((_, module)) => module,
        Err(e) => return Err(format!("parse: {e:?}")),
    };
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => {
                return Err(format!("{e:?}"))
            },
        };
    }
    Ok(out.take())
}

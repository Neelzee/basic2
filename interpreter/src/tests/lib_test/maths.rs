use std::{cell::RefCell, rc::Rc};

use parser::{pmod::PModule, utils::{Input, convert_error}};

use crate::interpreter::{gst::{GlobalSymbolTable, Printer}, gstate::IR, interpret};

const LIB_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../lib");

pub fn run(body: &str) -> Result<Vec<String>, String> {
    let src: &'static str =
        Box::leak(format!("BEGIN MODULE T\n{body}\nMODULE T END").into_boxed_str());
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    let input = Input::new(src);
    let mut gst = GlobalSymbolTable::new()
        .with_module_root(LIB_DIR)
        .with_printer(Printer::new(move |s| sink.borrow_mut().push(s.to_string())));
    let module = match PModule::parse_program(input) {
        Ok((_, module)) => module,
        Err(e) => return Err(convert_error(input, e)),
    };
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => {
                return Err(e.convert_error())
            },
        };
    }
    Ok(out.take())
}

#[test]
fn test_bigint() {
    let adding_big_ints = r##"
    IMPORT MODULE MATHS GREEDILY;
    IMPORT MODULE PRELUDE GREEDILY;
    LET no_negative_0 = BigInt([], TRUE);
    INVOKE PRINT("no_negative_0=" + show(no_negative_0));
    LET two_plus_two_is_four = BigInt([2], FALSE) + BigInt([2], FALSE);
    #INVOKE PRINT(two_plus_two_is_four::limbs);
    INVOKE PRINT("two_plus_two_is_four=" + show(two_plus_two_is_four));
    LET overflow = BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE) * BigInt([10], FALSE);
    #INVOKE PRINT(overflow::limbs);
    INVOKE PRINT("overflow=" + show(overflow));
    "##;
    let ys = vec![
        "no_negative_0=0",
        "two_plus_two_is_four=4",
        "overflow=10000000000"
    ];
    match run(adding_big_ints) {
        Ok(xs) => assert_eq!(xs, ys),
        Err(err) => eprintln!("{err}"),
    }
}

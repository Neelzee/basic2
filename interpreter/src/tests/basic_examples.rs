use parser::{pmod::PModule, utils::Input};
use std::{fs::File, io::Read};

#[test]
fn test_hello_world() {
    let mut file = File::open("../assets/basic-examples/HelloWorld.b2").unwrap();
    let mut buf = String::new();
    file.read_to_string(&mut buf).unwrap();
    let module_res = PModule::parse_program(Input::new(&buf));
    assert!(module_res.is_ok(), "{module_res:?}");
}

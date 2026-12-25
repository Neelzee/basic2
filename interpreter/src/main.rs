use std::io;

use common::ToB2;
use interpreter::{
    Interpret, InterpretTerminal,
    interpreter::{eval_line, gst::GlobalSymbolTable, gstate::IR, native::load_prelude},
};
use parser::{pexpr::PExpr, pstmt::PStmt, utils::Input};

pub fn main() {
    let stdin = io::stdin();
    let mut gst = load_prelude(GlobalSymbolTable::new());
    loop {
        let mut buff = String::new();
        let _ = stdin.read_line(&mut buff);
        if buff.contains(":q!") {
            break;
        } else {
            // Don't look at my memory issues, thanks
            let buff: &'static str = Box::leak(buff.into_boxed_str());
            match eval_line(gst.clone(), buff) {
                Ok((g, v)) => {
                    println!("{}", v.to_b2());
                    gst = g;
                }
                Err(err) => {
                    eprintln!("[Error] {}", err.message);
                }
            }
        }
    }
}

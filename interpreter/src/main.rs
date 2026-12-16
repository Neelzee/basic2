use std::io;

use interpreter::{Interpret, InterpretTerminal, interpreter::{eval_line, gst::{GlobalSymbolTable, native}, gstate::IR}};
use parser::{pexpr::PExpr, pstmt::PStmt, utils::Input};

pub fn main() {
    let stdin = io::stdin();
    let mut gst = GlobalSymbolTable::new();
    gst = native(gst);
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
                    println!("{v:?}");
                    gst = g;
                },
                Err(err) => {
                    eprintln!("{}", err.message);
                },
            }
        }
    }
}

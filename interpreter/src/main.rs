use std::io;

use interpreter::{Interpret, InterpretTerminal, interpreter::{gst::{GlobalSymbolTable, native}, gstate::IR}};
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
            let input = Input::new(buff);
            let (expr, stmt): (Option<PExpr>, Option<PStmt>) = match PStmt::parse_statement(input.clone()) {
                Ok(stmt) => (None, Some(stmt.1)),
                Err(_) => match PExpr::parse_expr(input) {
                    Ok((_, val)) => (Some(val), None),
                    Err(ie) => {
                        eprintln!("[Error] {ie:?}");
                        continue;
                    },
                },
            };
            if let Some(stmt) = stmt {
                match InterpretTerminal::interpret_stmt(gst.clone(), stmt) {
                    IR::Ok { gst: g, val } => {
                        gst = g;
                        println!("{val:?}");
                        continue
                    },
                    IR::Err(ie) => {
                        eprintln!("[Error] {ie:?}");
                        continue;
                    },
                }
            }

            if let Some(expr) = expr {
                match InterpretTerminal::interpret_expr(gst.clone(), expr) {
                    IR::Ok { gst: g, val } => {
                        gst = g;
                        println!("{val:?}");
                        continue
                    },
                    IR::Err(ie) => {
                        eprintln!("[Error] {ie:?}");
                        continue;
                    },
                }
            }
        }
    }
}

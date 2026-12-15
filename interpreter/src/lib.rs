use crate::interpreter::gst::GlobalSymbolTable;
use crate::{
    common::utils::nil,
    interpreter::{
        gstate::{Completion, IR},
        run_block,
    },
};
use ::common::spanned::Spanned;
use parser::{
    pexpr::PExpr,
    pmod::PModule,
    pstmt::PStmt::{self},
};

pub mod common;
pub mod interpreter;
pub mod stdlib;

#[cfg(test)]
mod tests;

pub trait Interpret<'a> {
    fn interpret_module(gst: GlobalSymbolTable<'a>, module: PModule<'a>) -> IR<'a, PExpr<'a>>;

    fn interpret_stmt(gst: GlobalSymbolTable<'a>, stmt: PStmt<'a>) -> IR<'a, PExpr<'a>>;

    fn interpret_expr(gst: GlobalSymbolTable<'a>, expr: PExpr<'a>) -> IR<'a, PExpr<'a>>;
}

pub struct InterpretTerminal;

impl<'a> Interpret<'a> for InterpretTerminal {
    fn interpret_module(gst: GlobalSymbolTable<'a>, module: PModule<'a>) -> IR<'a, PExpr<'a>> {
        match run_block(gst, module.statements()) {
            IR::Ok {
                gst,
                val: Completion::Normal(val),
            }
            | IR::Ok {
                gst,
                val: Completion::Return(val),
            } => IR::Ok { gst, val: val.node },
            IR::Ok { gst, .. } => IR::Ok {
                gst,
                val: PExpr::Nil,
            },
            IR::Err(ie) => IR::Err(ie),
        }
    }

    fn interpret_stmt(gst: GlobalSymbolTable<'a>, stmt: PStmt<'a>) -> IR<'a, PExpr<'a>> {
        match interpreter::interpret(gst, stmt) {
            IR::Ok {
                gst,
                val: Completion::Normal(val),
            }
            | IR::Ok {
                gst,
                val: Completion::Return(val),
            } => IR::Ok { gst, val: val.node },
            IR::Ok { gst, .. } => IR::Ok {
                gst,
                val: PExpr::Nil,
            },
            IR::Err(ie) => IR::Err(ie),
        }
    }

    fn interpret_expr(gst: GlobalSymbolTable<'a>, expr: PExpr<'a>) -> IR<'a, PExpr<'a>> {
        match interpreter::eval_expr(&gst, Spanned::empty(expr)) {
            Ok(Spanned { node: val, .. }) => IR::Ok { gst, val },
            Err(ie) => IR::Err(ie),
        }
    }
}

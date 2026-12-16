use common::ToB2;
use interpreter::interpreter::{
    eval_line,
    gst::{GlobalSymbolTable, native},
    gstate::IR,
    interpret,
};
use parser::{pexpr::PExpr, pmod::PModule, utils::{Input, convert_error}};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub struct Repl {
    gst: GlobalSymbolTable<'static>,
}

#[wasm_bindgen]
pub struct EvalResult {
    ok: bool,
    output: String,
    line: usize,
    col: usize,
    message: String,
}

#[wasm_bindgen]
impl EvalResult {
    pub fn ok(&self) -> bool {
        self.ok
    }

    pub fn output(&self) -> String {
        self.output.clone()
    }

    pub fn message(&self) -> String {
        self.message.clone()
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn col(&self) -> usize {
        self.col
    }
}

#[wasm_bindgen]
impl Repl {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        console_error_panic_hook::set_once();
        Self {
            gst: native(GlobalSymbolTable::new()),
        }
    }

    pub fn eval(&mut self, line: &str) -> EvalResult {
        // Nothing to see here
        let line: &'static str = Box::leak(line.to_owned().into_boxed_str());
        match eval_line(self.gst.clone(), line) {
            Ok((gst, expr)) => {
                self.gst = gst;
                EvalResult {
                    ok: true,
                    output: expr.to_b2(),
                    line: 0,
                    col: 0,
                    message: String::new(),
                }
            }
            Err(err) => EvalResult {
                ok: false,
                output: String::new(),
                line: err.line,
                col: err.col,
                message: err.message,
            },
        }
    }

    pub fn reset(&mut self) {
        self.gst = native(GlobalSymbolTable::new());
    }
}

#[wasm_bindgen]
pub fn run_program(src: &str) -> EvalResult {
    console_error_panic_hook::set_once();
    let mut gst = native(GlobalSymbolTable::new());
    let input = Input::new(src);
    match PModule::parse_program(input) {
        Ok((_, module)) => {
            let mut output = PExpr::Nil;
            for stmt in module.statements() {
                match interpret(gst, stmt) {
                    IR::Ok { gst: g, val } => {
                        gst = g;
                        output = val.inner_or_nil().node;
                    }
                    IR::Err(err) => {
                        let (line, col) = err.location();
                        return EvalResult {
                            ok: false,
                            output: String::new(),
                            line,
                            col,
                            message: format!("{:?}", err),
                        };
                    }
                }
            }
            EvalResult {
                ok: true,
                output: output.to_b2(),
                line: 0,
                col: 0,
                message: String::new()
            }
        }
        Err(err) => EvalResult {
            ok: false,
            output: err.to_string(),
            line: 0,
            col: 0,
            message: convert_error(input, err),
        },
    }
}

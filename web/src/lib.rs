use common::ToB2;
use interpreter::interpreter::{
    EvalError, eval_line,
    gst::{GlobalSymbolTable, Printer, Reader},
    gstate::IR,
    interpret,
};
use parser::{
    pexpr::PExpr,
    pmod::PModule,
    utils::{Input, convert_error},
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
use wasm_bindgen::prelude::wasm_bindgen;

type Stdin = Rc<RefCell<VecDeque<String>>>;

fn new_gst(out: &Rc<RefCell<String>>, inp: &Stdin) -> GlobalSymbolTable<'static> {
    let (print_out, prompt_out) = (out.clone(), out.clone());
    let inp = inp.clone();
    GlobalSymbolTable::new()
        .with_module_source(baked::baked_prelude())
        .with_module_root(baked::BAKED_ROOT)
        .with_printer(Printer::new(move |s| {
            let mut buf = print_out.borrow_mut();
            buf.push_str(s);
            buf.push('\n');
        }))
        .with_reader(Reader::new(move |prompt| {
            prompt_out.borrow_mut().push_str(prompt);
            inp.borrow_mut().pop_front()
        }))
}

mod baked;

#[cfg(test)]
mod tests;

#[wasm_bindgen]
pub struct Repl {
    gst: GlobalSymbolTable<'static>,
    out: Rc<RefCell<String>>,
    inp: Stdin,
}

#[wasm_bindgen]
pub struct EvalResult {
    ok: bool,
    output: String,
    stdout: String,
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

    pub fn stdout(&self) -> String {
        self.stdout.clone()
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
        let out = Rc::new(RefCell::new(String::new()));
        let inp: Stdin = Rc::new(RefCell::new(VecDeque::new()));
        Self {
            gst: new_gst(&out, &inp),
            out,
            inp,
        }
    }

    pub fn push_input(&mut self, text: &str) {
        self.inp
            .borrow_mut()
            .extend(text.lines().map(str::to_owned));
    }

    pub fn eval(&mut self, line: &str) -> EvalResult {
        // Nothing to see here
        let line: &'static str = Box::leak(line.to_owned().into_boxed_str());
        let gst = self.gst.clone();
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eval_line(gst, line)))
                .unwrap_or_else(|p| {
                    let msg = p
                        .downcast_ref::<&str>()
                        .map(|s| s.to_string())
                        .or_else(|| p.downcast_ref::<String>().cloned())
                        .unwrap_or_default();
                    Err(EvalError {
                        line: 1,
                        col: 1,
                        message: format!("internal error: {msg}"),
                    })
                });
        let stdout = std::mem::take(&mut *self.out.borrow_mut());
        match result {
            Ok((gst, expr)) => {
                self.gst = gst;
                EvalResult {
                    ok: true,
                    output: expr.to_b2(),
                    stdout,
                    line: 0,
                    col: 0,
                    message: String::new(),
                }
            }
            Err(err) => EvalResult {
                ok: false,
                output: String::new(),
                stdout,
                line: err.line,
                col: err.col,
                message: err.message,
            },
        }
    }

    pub fn reset(&mut self) {
        self.out.borrow_mut().clear();
        self.inp.borrow_mut().clear();
        self.gst = new_gst(&self.out, &self.inp);
    }
}

#[wasm_bindgen]
pub fn run_program(src: &str) -> EvalResult {
    run_program_with_input(src, "")
}

#[wasm_bindgen]
pub fn run_program_with_input(src: &str, stdin: &str) -> EvalResult {
    console_error_panic_hook::set_once();
    let out = Rc::new(RefCell::new(String::new()));
    let inp: Stdin = Rc::new(RefCell::new(stdin.lines().map(str::to_owned).collect()));
    let mut gst = new_gst(&out, &inp);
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
                            stdout: out.take(),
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
                stdout: out.take(),
                line: 0,
                col: 0,
                message: String::new(),
            }
        }
        Err(err) => EvalResult {
            ok: false,
            output: err.to_string(),
            stdout: String::new(),
            line: 0,
            col: 0,
            message: convert_error(input, err),
        },
    }
}

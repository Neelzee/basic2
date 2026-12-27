use common::ToB2;
use interpreter::interpreter::{
    EvalError, eval_line,
    gst::{GlobalSymbolTable, Printer, Reader},
    gstate::IR,
    interpret,
    module_source::MemorySource,
};
use parser::{
    pexpr::PExpr,
    pmod::PModule,
    utils::{Input, convert_error},
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
use wasm_bindgen::prelude::wasm_bindgen;

type Stdin = Rc<RefCell<VecDeque<String>>>;

fn new_gst(
    out: &Rc<RefCell<String>>,
    inp: &Stdin,
    source: MemorySource,
) -> GlobalSymbolTable<'static> {
    let (print_out, prompt_out) = (out.clone(), out.clone());
    let inp = inp.clone();
    GlobalSymbolTable::new()
        .with_module_source(source)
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
    modules: Vec<(String, String)>,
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

impl EvalResult {
    fn failure(message: String) -> Self {
        Self {
            ok: false,
            output: String::new(),
            stdout: String::new(),
            line: 0,
            col: 0,
            message,
        }
    }

    fn success(output: String, stdout: String) -> Self {
        Self {
            ok: true,
            output,
            stdout,
            line: 0,
            col: 0,
            message: String::new(),
        }
    }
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
            gst: new_gst(&out, &inp, baked::baked_prelude()),
            out,
            inp,
            modules: Vec::new(),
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
        let source = baked::source_with(&self.modules).unwrap_or_else(|_| baked::baked_prelude());
        self.gst = new_gst(&self.out, &self.inp, source);
    }

    pub fn add_module(&mut self, name: &str, src: &str) -> EvalResult {
        let mut modules = self.modules.clone();
        modules.retain(|(existing, _)| existing != name);
        modules.push((name.to_owned(), src.to_owned()));
        match baked::source_with(&modules) {
            Ok(source) => {
                self.modules = modules;
                self.gst = self.gst.clone().with_module_source(source);
                EvalResult::success(String::new(), String::new())
            }
            Err(message) => EvalResult::failure(message),
        }
    }
}

#[wasm_bindgen]
pub fn run_program(src: &str) -> EvalResult {
    run_program_with_input(src, "")
}

#[wasm_bindgen]
pub fn run_program_with_input(src: &str, stdin: &str) -> EvalResult {
    run_with_source(src, stdin, baked::baked_prelude())
}

#[wasm_bindgen]
pub fn run_program_with_modules(
    src: &str,
    stdin: &str,
    names: Vec<String>,
    sources: Vec<String>,
) -> EvalResult {
    if names.len() != sources.len() {
        return EvalResult::failure(format!(
            "names and sources must have the same length, got {} names and {} sources",
            names.len(),
            sources.len()
        ));
    }
    let modules: Vec<(String, String)> = names.into_iter().zip(sources).collect();
    match baked::source_with(&modules) {
        Ok(source) => run_with_source(src, stdin, source),
        Err(message) => EvalResult::failure(message),
    }
}

fn run_with_source(src: &str, stdin: &str, source: MemorySource) -> EvalResult {
    console_error_panic_hook::set_once();
    let out = Rc::new(RefCell::new(String::new()));
    let inp: Stdin = Rc::new(RefCell::new(stdin.lines().map(str::to_owned).collect()));
    let mut gst = new_gst(&out, &inp, source);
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
                            message: format!("{}", err.convert_error()),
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

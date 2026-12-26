use std::{fs::read_to_string, io, path::PathBuf};

use common::ToB2;
use interpreter::{common::utils::nil, interpreter::{eval_line, gst::GlobalSymbolTable, gstate::{Completion, IR}, interpret}};
use parser::{pmod::PModule, utils::{Input, convert_error}};

const PRELUDE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../prelude");

fn with_prelude(mut gst: GlobalSymbolTable<'static>) -> GlobalSymbolTable<'static> {
    let previous_root = gst.module_root().to_path_buf();
    let src: &'static str =
        "BEGIN MODULE Implicit\nIMPORT MODULE PRELUDE GREEDILY;\nMODULE Implicit END";
    gst = gst.with_module_root(PRELUDE_DIR);
    match PModule::parse_program(Input::new(src)) {
        Ok((_, module)) => {
            for stmt in module.statements() {
                gst = match interpret(gst.clone(), stmt) {
                    IR::Ok { gst, .. } => gst,
                    IR::Err(ie) => {
                        eprintln!("[Error]: Failed to load prelude: {}", ie.convert_error());
                        break;
                    }
                };
            }
        }
        Err(err) => eprintln!("[Error]: Failed to parse prelude import: {err:?}"),
    }
    gst.with_module_root(previous_root)
}

fn fresh(root: &PathBuf) -> GlobalSymbolTable<'static> {
    with_prelude(GlobalSymbolTable::new().with_module_root(root.clone()))
}

pub fn main() {
    let stdin = io::stdin();
    let mut root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut gst = fresh(&root);
    loop {
        let mut buff = String::new();
        let _ = stdin.read_line(&mut buff);
        buff = buff.trim().to_string();
        if buff.starts_with(":") {
            match Cmd::parse_command(&buff.replacen(":", "", 1)) {
                Cmd::Exit => return,
                Cmd::LoadFile(file) => {
                    match read_to_string(root.join(&file)) {
                        Ok(contents) => {

                            // Don't look at my memory issues, thanks
                            let contents: &'static str = Box::leak(contents.into_boxed_str());
                            let input = Input::new(&contents);
                            match PModule::parse_program(input) {
                                Ok((l, pm)) if l.trim().is_empty() => {
                                    match pm.statements().into_iter().fold(IR::Ok { gst: gst.clone(), val: nil() }, |acc, c| {
                                        match acc {
                                            IR::Ok { gst: g, .. } => interpret(g, c),
                                            IR::Err(ie) => IR::Err(ie),
                                        }
                                    }) {
                                        IR::Ok { gst: g, .. } => {
                                            gst = g;
                                        },
                                        IR::Err(ie) => {
                                            eprintln!("[Error]: {}", ie.convert_error());
                                            continue;
                                        },
                                    }
                                }
                                Ok((l, _)) => {
                                    eprintln!("[Error]: Failed to parse {file}, could not parse: {l}");
                                    continue;
                                },
                                Err(err) => {
                                    eprintln!("[Error]: {}", convert_error(input, err));
                                    continue;
                                }
                            }
                        },
                        Err(err) => {
                            eprintln!("[Error]: {err:?}");
                            continue;
                        },
                    }
                },
                Cmd::ClearGst => {
                    gst = fresh(&root);
                    continue;
                },
                Cmd::Root(None) => {
                    println!("{}", gst.module_root().display());
                    continue;
                },
                Cmd::Root(Some(dir)) => {
                    let target = root.join(&dir);
                    match target.canonicalize() {
                        Ok(dir) if dir.is_dir() => {
                            gst = gst.with_module_root(dir.clone());
                            root = dir;
                        }
                        _ => eprintln!("[Error]: {} is not a directory", target.display()),
                    }
                    continue;
                },
                Cmd::Ls => {
                    match std::fs::read_dir(gst.module_root()) {
                        Ok(entries) => {
                            let mut names: Vec<String> = entries
                                .filter_map(Result::ok)
                                .map(|e| {
                                    let name = e.file_name().to_string_lossy().into_owned();
                                    if e.path().is_dir() { format!("{name}/") } else { name }
                                })
                                .collect();
                            names.sort();
                            for name in names {
                                println!("{name}");
                            }
                        }
                        Err(err) => eprintln!("[Error]: {err}"),
                    }
                    continue;
                },
                Cmd::Help => {
                    println!(":q!           # Quits");
                    println!(":load <file>  # Loads file");
                    println!(":clear        # Clears SymbolTable");
                    println!(":root [dir]   # Shows or sets the module root");
                    println!(":ls           # Lists the files in the module root");
                    println!(":help         # Prints this help meny");
                },
                Cmd::Noop => continue,
            }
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

enum Cmd {
    Exit,
    Noop,
    LoadFile(String),
    ClearGst,
    Root(Option<String>),
    Ls,
    Help,
}

impl Cmd {
    fn parse_command(s: &str) -> Self {
        let mut sl = s.split_whitespace();
        match sl.next() {
            Some("q!") => Self::Exit,
            Some("load") => Self::LoadFile(sl.next().unwrap_or_default().trim().to_string()),
            Some("clear") => Self::ClearGst,
            Some("root") => Self::Root(sl.next().map(str::to_string)),
            Some("ls") => Self::Ls,
            Some("help") => Self::Help,
            _ => Self::Noop
        }
    }
}

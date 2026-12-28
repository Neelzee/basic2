use common::ToB2;
use interpreter::{
    common::utils::nil,
    interpreter::{eval_line, gst::GlobalSymbolTable, gstate::IR, interpret, with_prelude},
};
use parser::{
    pmod::PModule,
    utils::{Input, convert_error},
};
use crossterm::{
    cursor::MoveTo,
    execute,
    terminal::{Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use rustyline::{DefaultEditor, error::ReadlineError};
use std::{fs::read_to_string, io::{self, IsTerminal}, path::PathBuf};

struct AltScreen {
    active: bool,
}

impl AltScreen {
    fn enter() -> Self {
        let active = io::stdout().is_terminal()
            && execute!(io::stdout(), EnterAlternateScreen, MoveTo(0, 0)).is_ok();
        if active {
            let _ = ctrlc::set_handler(|| {
                let _ = execute!(io::stdout(), LeaveAlternateScreen);
                std::process::exit(130);
            });
        }
        Self { active }
    }
}

impl Drop for AltScreen {
    fn drop(&mut self) {
        if self.active {
            let _ = execute!(io::stdout(), LeaveAlternateScreen);
        }
    }
}

fn fresh(root: &PathBuf) -> GlobalSymbolTable<'static> {
    let gst = GlobalSymbolTable::new().with_module_root(root.clone());
    match with_prelude(gst.clone()) {
        Ok(gst) => gst,
        Err(err) => {
            eprintln!("[Error]: {err}");
            gst
        }
    }
}

pub fn repl() {
    let _screen = AltScreen::enter();
    let mut rl = DefaultEditor::new().expect("failed to initialise line editor");
    let history_path = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".b2_history"));
    if let Some(p) = &history_path {
        let _ = rl.load_history(p);
    }
    let mut root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut gst = fresh(&root);
    loop {
        let line = match rl.readline("> ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => continue,
            Err(_) => break,
        };
        if !line.trim().is_empty() {
            let _ = rl.add_history_entry(line.as_str());
        }
        let buff = line.trim().to_string();
        if buff.starts_with(":") {
            match Cmd::parse_command(&buff.replacen(":", "", 1)) {
                Cmd::Exit => break,
                Cmd::LoadFile(file) => {
                    match read_to_string(root.join(&file)) {
                        Ok(contents) => {
                            // Don't look at my memory issues, thanks
                            let contents: &'static str = Box::leak(contents.into_boxed_str());
                            let input = Input::new(&contents);
                            match PModule::parse_program(input) {
                                Ok((_, pm)) => {
                                    match pm.statements().into_iter().fold(
                                        IR::Ok {
                                            gst: gst.clone(),
                                            val: nil(),
                                        },
                                        |acc, c| match acc {
                                            IR::Ok { gst: g, .. } => interpret(g, c),
                                            IR::Err(ie) => IR::Err(ie),
                                        },
                                    ) {
                                        IR::Ok { gst: g, .. } => {
                                            gst = g;
                                        }
                                        IR::Err(ie) => {
                                            eprintln!("[Error]: {}", ie.convert_error());
                                            continue;
                                        }
                                    }
                                }
                                Err(err) => {
                                    eprintln!("[Error]: {}", convert_error(input, err));
                                    continue;
                                }
                            }
                        }
                        Err(err) => {
                            eprintln!("[Error]: {err:?}");
                            continue;
                        }
                    }
                }
                Cmd::ClearGst => {
                    gst = fresh(&root);
                    if io::stdout().is_terminal() {
                        let _ = execute!(io::stdout(), Clear(ClearType::All), MoveTo(0, 0));
                    }
                    continue;
                }
                Cmd::Root(None) => {
                    println!("{}", gst.module_root().display());
                    continue;
                }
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
                }
                Cmd::Ls => {
                    match std::fs::read_dir(gst.module_root()) {
                        Ok(entries) => {
                            let mut names: Vec<String> = entries
                                .filter_map(Result::ok)
                                .map(|e| {
                                    let name = e.file_name().to_string_lossy().into_owned();
                                    if e.path().is_dir() {
                                        format!("{name}/")
                                    } else {
                                        name
                                    }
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
                }
                Cmd::Help => {
                    Cmd::help();
                    continue;
                }
                Cmd::Noop => {
                    println!("Unknown command");
                    Cmd::help();
                    continue;
                },
            }
        } else if buff.len() == 0 {
            println!();
            continue;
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
    if let Some(p) = &history_path {
        let _ = rl.save_history(p);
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
            Some("q") => Self::Exit,
            Some("load") => Self::LoadFile(sl.next().unwrap_or_default().trim().to_string()),
            Some("clear") => Self::ClearGst,
            Some("root") => Self::Root(sl.next().map(str::to_string)),
            Some("ls") => Self::Ls,
            Some("help") => Self::Help,
            _ => Self::Noop,
        }
    }

    pub fn help() {
                    println!(":q            # Quits");
                    println!(":load <file>  # Loads file");
                    println!(":clear        # Clears SymbolTable and the screen");
                    println!(":root [dir]   # Shows or sets the module root");
                    println!(":ls           # Lists the files in the module root");
                    println!(":help         # Prints this help meny");
    }
}

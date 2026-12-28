#[cfg(feature = "repl")]
mod repl;

pub fn main() {
    #[cfg(feature = "repl")]
    return repl::repl();

    #[cfg(feature = "interpreter")]
    return interpreter::interpreter::interpret_file();

    panic!("Use one of the features: repl or interpreter");
}

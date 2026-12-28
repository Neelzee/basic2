mod assets;
mod basic_examples;
mod calls;
mod dispatch;
mod enums;
mod generics;
mod impl_bounds;
mod import_assets;
mod imports;
mod input;
mod len;
mod methods;
mod module_paths;
mod prelude;
mod print;
mod reassign;
mod scopes;
mod scoping;
mod skills;
mod support;
mod types;
mod values;
mod when;
mod stackoverflow;


pub fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}
mod fn_values;

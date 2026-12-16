use crate::interpreter::{
    gst::GlobalSymbolTable,
    gstate::{IE, IR},
    interpret,
};
use common::spanned::Spanned;
use parser::{common::primitive::Primitive, pexpr::PExpr, pmod::PModule, utils::Input};

pub type NativeFnImpl = for<'a> fn(
    &GlobalSymbolTable<'a>,
    Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>>;

pub fn lookup_native(name: &str) -> Option<NativeFnImpl> {
    match name {
        "WRITE" => Some(write_fn),
        _ => None,
    }
}

fn write_fn<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match args.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(Primitive::Str(s)),
                ..
            },
        ] => {
            gst.print(s);
            Ok(Spanned::empty(PExpr::Nil))
        }
        _ => Err(IE::FnErrArgumentParity {
            expected: 1,
            got: args.len(),
        }),
    }
}

const PRELUDE: &str = include_str!("prelude.b2");

pub fn load_prelude<'a>(mut gst: GlobalSymbolTable<'a>) -> GlobalSymbolTable<'a> {
    let module = match PModule::parse_program(Input::new(PRELUDE)) {
        Ok((_, module)) => module,
        Err(e) => panic!("The prelude does not parse: {e:?}"),
    };
    for stmt in module.statements() {
        gst = match interpret(gst, stmt) {
            IR::Ok { gst, .. } => gst,
            IR::Err(e) => panic!("The prelude does not run: {e:?}"),
        };
    }
    gst
}

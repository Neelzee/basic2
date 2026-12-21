use crate::interpreter::{
    call_method, eval_expr,
    gst::GlobalSymbolTable,
    gstate::{IE, IR},
    interpret,
};
use common::consts::skills::{EQ_METHOD_SKILL_KW, EQ_SKILL_KW};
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

pub fn enum_equality<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
    expect_equal: bool,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let [l, r] = args.as_slice() else {
        return Err(IE::FnErrArgumentParity {
            expected: 2,
            got: args.len(),
        });
    };
    let equal = match (&l.node, &r.node) {
        (
            PExpr::Enum { ident: li, instance: ln, values: lv },
            PExpr::Enum { ident: ri, instance: rn, values: rv },
        ) => {
            if li.node != ri.node || ln.node != rn.node || lv.len() != rv.len() {
                false
            } else {
                let mut all = true;
                for (a, b) in lv.iter().zip(rv) {
                    let a = eval_expr(gst, a.clone())?;
                    let b = eval_expr(gst, b.clone())?;
                    let same = call_method(gst, EQ_SKILL_KW, EQ_METHOD_SKILL_KW, vec![a, b])?;
                    if !matches!(same.node, PExpr::Literal(Primitive::Bool(true))) {
                        all = false;
                        break;
                    }
                }
                all
            }
        }
        _ => false,
    };
    Ok(Spanned::new(
        l.span.clone(),
        PExpr::Literal(Primitive::Bool(equal == expect_equal)),
    ))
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

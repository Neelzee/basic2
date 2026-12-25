use crate::common::utils::infer_type;
use crate::interpreter::{
    call_method, eval_expr,
    gst::GlobalSymbolTable,
    gstate::{IE, IR},
    interpret,
};
use common::ToB2;
use common::consts::skills::{
    EQ_METHOD_SKILL_KW, EQ_SKILL_KW, PRINT_METHOD_SKILL_KW, PRINT_SKILL_KW,
};
use common::identifier::{Identifier, Reference};
use common::spanned::Spanned;
use parser::{common::primitive::Primitive, pexpr::PExpr, pmod::PModule, utils::Input};

pub type NativeFnImpl = for<'a> fn(
    &GlobalSymbolTable<'a>,
    Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>>;

pub fn lookup_native(name: &str) -> Option<NativeFnImpl> {
    match name {
        "WRITE" => Some(write_fn),
        "INPUT" => Some(input_fn),
        "PARSE_INT" => Some(parse_int_fn),
        "APPEND" => Some(append_fn),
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
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let [l, r] = args.as_slice() else {
        return Err(IE::FnErrArgumentParity {
            expected: 2,
            got: args.len(),
        });
    };
    let equal = match (&l.node, &r.node) {
        (
            PExpr::Enum {
                ident: li,
                instance: ln,
                values: lv,
            },
            PExpr::Enum {
                ident: ri,
                instance: rn,
                values: rv,
            },
        ) => {
            if li.node != ri.node || ln.node != rn.node || lv.len() != rv.len() {
                false
            } else {
                let mut all = true;
                for (a, b) in lv.iter().zip(rv) {
                    let a = eval_expr(gst, a.clone())?;
                    let b = eval_expr(gst, b.clone())?;
                    let same = call_method(
                        gst,
                        Identifier::local(EQ_SKILL_KW),
                        EQ_METHOD_SKILL_KW,
                        vec![a, b],
                    )?;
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
        PExpr::Literal(Primitive::Bool(equal)),
    ))
}

pub fn enum_show<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let [value] = args.as_slice() else {
        return Err(IE::FnErrArgumentParity {
            expected: 1,
            got: args.len(),
        });
    };
    let PExpr::Enum {
        ident,
        instance,
        values,
    } = &value.node
    else {
        return Err(IE::FnErrArgumentParity {
            expected: 1,
            got: args.len(),
        });
    };
    let mut shown = Vec::with_capacity(values.len());
    for payload in values {
        let payload = eval_expr(gst, payload.clone())?;
        match call_method(
            gst,
            Identifier::local(PRINT_SKILL_KW),
            PRINT_METHOD_SKILL_KW,
            vec![payload],
        )?
        .node
        {
            PExpr::Literal(Primitive::Str(s)) => shown.push(s),
            other => shown.push(other.to_b2()),
        }
    }
    let text = if shown.is_empty() {
        format!("{}.{}", ident.node, instance.node)
    } else {
        format!("{}.{}({})", ident.node, instance.node, shown.join(", "))
    };
    Ok(Spanned::new(
        value.span.clone(),
        PExpr::Literal(Primitive::Str(text)),
    ))
}

fn show_value<'a>(
    gst: &GlobalSymbolTable<'a>,
    value: Spanned<PExpr<'a>>,
) -> Result<String, IE<'a>> {
    let value = eval_expr(gst, value)?;
    Ok(
        match call_method(
            gst,
            Identifier::local(PRINT_SKILL_KW),
            PRINT_METHOD_SKILL_KW,
            vec![value],
        )?
        .node
        {
            PExpr::Literal(Primitive::Str(s)) => s,
            other => other.to_b2(),
        },
    )
}

pub fn list_show<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let [
        Spanned {
            node: PExpr::List(items),
            span,
        },
    ] = args.as_slice()
    else {
        return Err(IE::FnErrArgumentParity {
            expected: 1,
            got: args.len(),
        });
    };
    let shown = items
        .iter()
        .map(|item| show_value(gst, item.clone()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Spanned::new(
        span.clone(),
        PExpr::Literal(Primitive::Str(format!("[{}]", shown.join(", ")))),
    ))
}

pub fn tuple_show<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let [
        Spanned {
            node: PExpr::Tuple(fst, snd),
            span,
        },
    ] = args.as_slice()
    else {
        return Err(IE::FnErrArgumentParity {
            expected: 1,
            got: args.len(),
        });
    };
    let fst = show_value(gst, (**fst).clone())?;
    let snd = show_value(gst, (**snd).clone())?;
    Ok(Spanned::new(
        span.clone(),
        PExpr::Literal(Primitive::Str(format!("({fst}, {snd})"))),
    ))
}

fn hopefully<'a>(variant: &'static str, values: Vec<Spanned<PExpr<'a>>>) -> Spanned<PExpr<'a>> {
    Spanned::empty(PExpr::Enum {
        ident: Spanned::empty(Reference::written("Hopefully")),
        instance: Spanned::empty(variant),
        values,
    })
}

fn single_str<'p, 'a>(args: &'p [Spanned<PExpr<'a>>]) -> Result<&'p str, IE<'a>> {
    match args {
        [
            Spanned {
                node: PExpr::Literal(Primitive::Str(s)),
                ..
            },
        ] => Ok(s),
        _ => Err(IE::FnErrArgumentParity {
            expected: 1,
            got: args.len(),
        }),
    }
}

fn input_fn<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    let prompt = single_str(&args)?;
    Ok(match gst.read_line(prompt) {
        Some(line) => hopefully(
            "Gotcha",
            vec![Spanned::empty(PExpr::Literal(Primitive::Str(line)))],
        ),
        None => hopefully("Alas", vec![]),
    })
}

fn parse_int_fn<'a>(
    _gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    Ok(match single_str(&args)?.parse::<i32>() {
        Ok(n) => hopefully(
            "Gotcha",
            vec![Spanned::empty(PExpr::Literal(Primitive::Int(n)))],
        ),
        Err(_) => hopefully("Alas", vec![]),
    })
}

fn append_fn<'a>(
    gst: &GlobalSymbolTable<'a>,
    args: Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match args.as_slice() {
        [
            Spanned {
                node: PExpr::List(items),
                span,
            },
            elem,
        ] => {
            let compatible = items.first().map_or(true, |first| {
                infer_type(gst, &first.node) == infer_type(gst, &elem.node)
            });
            if !compatible {
                return Err(IE::OperandTypeMismatch {
                    expected: "an element of the same type as the list",
                    got: args.clone(),
                });
            }
            let mut items = items.clone();
            items.push(elem.clone());
            Ok(Spanned::new(span.clone(), PExpr::List(items)))
        }
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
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

use std::{
    collections::{HashMap, HashSet},
    path::{Path as FsPath, PathBuf},
    rc::Rc,
};

use common::{
    AsB2Type, ToB2,
    consts::{
        pstms::MODULE_PATH_KW,
        skills::{
            ADD_METHOD_SKILL_KW, ADD_SKILL_KW, AND_METHOD_SKILL_KW, AND_SKILL_KW,
            DIV_METHOD_SKILL_KW, DIV_SKILL_KW, EQ_METHOD_SKILL_KW, EQ_SKILL_KW,
            GEQ_METHOD_SKILL_KW, GEQ_SKILL_KW, GT_METHOD_SKILL_KW, GT_SKILL_KW,
            INDEX_METHOD_SKILL_KW, INDEX_SKILL_KW, LEN_METHOD_SKILL_KW, LEN_SKILL_KW,
            LEQ_METHOD_SKILL_KW, LEQ_SKILL_KW, LT_METHOD_SKILL_KW, LT_SKILL_KW,
            MOD_METHOD_SKILL_KW, MOD_SKILL_KW, MUL_METHOD_SKILL_KW, MUL_SKILL_KW,
            NEGATION_METHOD_SKILL_KW, NEGATION_SKILL_KW, OR_METHOD_SKILL_KW, OR_SKILL_KW,
            POW_METHOD_SKILL_KW, POW_SKILL_KW, PRINT_METHOD_SKILL_KW, PRINT_SKILL_KW,
            SUB_METHOD_SKILL_KW, SUB_SKILL_KW,
        },
    },
    identifier::{Identifier, Path, Reference},
    spanned::Spanned,
    symbol_table::{SymbolTable, visible_scopes},
    types::{MonoType, PolyType, Type},
};
use parser::{
    common::primitive::Primitive,
    pexpr::PExpr,
    pstmt::{
        ExportItem, ImportKind,
        decls::variants::{
            EnumDeclaration, FunctionDeclaration, StructDeclaration, TraitDecl, TypeAlias,
            VariableDeclaration, VariableDeclarationAssignment,
        },
        impls::FunctionImplementation,
    },
};

use crate::interpreter::{
    gstate::IE,
    native::{NativeFnImpl, enum_equality, enum_show, list_show, tuple_show},
};

use super::module_source::{FsSource, ModuleSource};

pub trait AsIdentifier<'a> {
    fn resolve(self, gst: &GlobalSymbolTable<'a>) -> Identifier<'a>;
}

impl<'a> AsIdentifier<'a> for &'a str {
    fn resolve(self, gst: &GlobalSymbolTable<'a>) -> Identifier<'a> {
        gst.canonical(Path::new(self))
    }
}

impl<'a> AsIdentifier<'a> for Path<'a> {
    fn resolve(self, gst: &GlobalSymbolTable<'a>) -> Identifier<'a> {
        gst.canonical(self)
    }
}

impl<'a> AsIdentifier<'a> for Identifier<'a> {
    fn resolve(self, _: &GlobalSymbolTable<'a>) -> Identifier<'a> {
        self
    }
}

impl<'a> AsIdentifier<'a> for Reference<'a> {
    fn resolve(self, gst: &GlobalSymbolTable<'a>) -> Identifier<'a> {
        match self {
            Reference::Written(path) => gst.canonical(path),
            Reference::Resolved(id) => id,
        }
    }
}

type Table<'a, T> = SymbolTable<'a, T, Identifier<'a>>;

pub type NativeFn = for<'a> fn(
    &GlobalSymbolTable<'a>,
    Vec<Spanned<PExpr<'a>>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>>;

#[derive(Clone)]
pub struct Printer(Rc<dyn Fn(&str)>);

impl Printer {
    pub fn new(f: impl Fn(&str) + 'static) -> Self {
        Self(Rc::new(f))
    }

    pub fn stdout() -> Self {
        Self(Rc::new(move |x| println!("{x}")))
    }

    pub fn print(&self, s: &str) {
        (self.0)(s)
    }
}

#[derive(Clone)]
pub struct Reader(Rc<dyn Fn(&str) -> Option<String>>);

impl Reader {
    pub fn new(f: impl Fn(&str) -> Option<String> + 'static) -> Self {
        Self(Rc::new(f))
    }

    pub fn stdin() -> Self {
        Self(Rc::new(|prompt| {
            use std::io::Write;
            print!("{prompt}");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            match std::io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_string()),
            }
        }))
    }

    pub fn read_line(&self, prompt: &str) -> Option<String> {
        (self.0)(prompt)
    }
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Reader").finish()
    }
}

impl std::fmt::Debug for Printer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Printer").finish()
    }
}

fn float_method<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(f32, f32) -> Result<f32, IE<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(l),
                span: ls,
            },
            Spanned {
                node: PExpr::Literal(r),
                span: rs,
            },
        ] => {
            let mut span = ls.clone();
            span.end = rs.end.clone();
            match (l, r) {
                (Primitive::Int(l), Primitive::Float(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Float(f((*l) as f32, *r)?)),
                )),
                (Primitive::Float(l), Primitive::Int(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Float(f(*l, (*r) as f32)?)),
                )),
                (Primitive::Float(l), Primitive::Float(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Float(f(*l, *r)?)),
                )),
                _ => Err(IE::OperandTypeMismatch {
                    expected: "INT or FLOAT",
                    got: xs.clone(),
                }),
            }
        }
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

fn int_method<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(i32, i32) -> Result<i32, IE<'a>>,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(l),
                span: ls,
            },
            Spanned {
                node: PExpr::Literal(r),
                span: rs,
            },
        ] => {
            let mut span = ls.clone();
            span.end = rs.end.clone();
            match (l, r) {
                (Primitive::Int(l), Primitive::Int(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Int(f(*l, *r)?)),
                )),
                (Primitive::Int(l), Primitive::Float(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Int(f(*l, (*r) as i32)?)),
                )),
                _ => Err(IE::OperandTypeMismatch {
                    expected: "INT",
                    got: xs.clone(),
                }),
            }
        }
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

fn logic_method<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(bool, bool) -> bool,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(l),
                span: ls,
            },
            Spanned {
                node: PExpr::Literal(r),
                span: rs,
            },
        ] => {
            let mut span = ls.clone();
            span.end = rs.end.clone();
            match (l, r) {
                (Primitive::Bool(l), Primitive::Bool(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Bool(f(*l, *r))),
                )),
                _ => Err(IE::OperandTypeMismatch {
                    expected: "BOOL",
                    got: xs.clone(),
                }),
            }
        }
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

fn comparrision_float<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(f32, f32) -> bool,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(l),
                ..
            },
            Spanned {
                node: PExpr::Literal(r),
                ..
            },
        ] => match (l, r) {
            (Primitive::Int(l), Primitive::Float(r)) => Ok(Spanned::empty(PExpr::Literal(
                Primitive::Bool(f(*l as f32, *r)),
            ))),
            (Primitive::Float(l), Primitive::Int(r)) => Ok(Spanned::empty(PExpr::Literal(
                Primitive::Bool(f(*l, *r as f32)),
            ))),
            (Primitive::Float(l), Primitive::Float(r)) => {
                Ok(Spanned::empty(PExpr::Literal(Primitive::Bool(f(*l, *r)))))
            }
            _ => Err(IE::OperandTypeMismatch {
                expected: "FLOAT",
                got: xs.clone(),
            }),
        },
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

fn comparrision_int<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(i32, i32) -> bool,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(l),
                ..
            },
            Spanned {
                node: PExpr::Literal(r),
                ..
            },
        ] => match (l, r) {
            (Primitive::Int(l), Primitive::Int(r)) => {
                Ok(Spanned::empty(PExpr::Literal(Primitive::Bool(f(*l, *r)))))
            }
            _ => Err(IE::OperandTypeMismatch {
                expected: "INT",
                got: xs.clone(),
            }),
        },
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

fn comparrision_str<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(&str, &str) -> bool,
) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            Spanned {
                node: PExpr::Literal(l),
                ..
            },
            Spanned {
                node: PExpr::Literal(r),
                ..
            },
        ] => match (l, r) {
            (Primitive::Str(l), Primitive::Str(r)) => {
                Ok(Spanned::empty(PExpr::Literal(Primitive::Bool(f(l, r)))))
            }
            _ => Err(IE::OperandTypeMismatch {
                expected: "STR",
                got: xs.clone(),
            }),
        },
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

pub fn lookup_native_method<'a>(
    gst: &GlobalSymbolTable<'a>,
    key: (Identifier<'a>, &str, Type<'a>),
) -> Option<MethodImpl<'a>> {
    match (key.0.ident, key.1, key.2) {
        (LEN_SKILL_KW, LEN_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [
                    Spanned {
                        node: PExpr::Literal(Primitive::Str(s)),
                        ..
                    },
                ] => Ok(Spanned::empty(PExpr::Literal(Primitive::Int(
                    s.chars().count() as i32,
                )))),
                _ => Err(IE::FnErrArgumentParity {
                    expected: 1,
                    got: xs.len(),
                }),
            }))
        }
        (LEN_SKILL_KW, LEN_METHOD_SKILL_KW, Type::Poly(PolyType::List(_))) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [
                    Spanned {
                        node: PExpr::List(xs),
                        ..
                    },
                ] => Ok(Spanned::empty(PExpr::Literal(Primitive::Int(
                    xs.len() as i32
                )))),
                _ => Err(IE::FnErrArgumentParity {
                    expected: 1,
                    got: xs.len(),
                }),
            }))
        }
        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::EnumType(id)))
            if gst.lookup_enum_decl(id.node).is_some() =>
        {
            Some(MethodImpl::Native(|gst, xs| enum_equality(gst, xs)))
        }
        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::EnumType(id)))
            if gst.lookup_enum_decl(id.node).is_some() =>
        {
            Some(MethodImpl::Native(|gst, xs| enum_show(gst, xs)))
        }

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Poly(PolyType::List(_))) => {
            Some(MethodImpl::Native(|gst, xs| list_show(gst, xs)))
        }
        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Poly(PolyType::Tuple { .. })) => {
            Some(MethodImpl::Native(|gst, xs| tuple_show(gst, xs)))
        }

        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                int_method(xs, |l, r| match l.overflowing_add(r) {
                    (r, false) => Ok(r),
                    _ => Err(IE::Overflow { rhs: r, lhs: l }),
                })
            }))
        }
        (SUB_SKILL_KW, SUB_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                int_method(xs, |l, r| match l.overflowing_sub(r) {
                    (r, false) => Ok(r),
                    _ => Err(IE::Overflow { rhs: r, lhs: l }),
                })
            }))
        }

        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                int_method(xs, |l, r| match l.overflowing_mul(r) {
                    (r, false) => Ok(r),
                    _ => Err(IE::Overflow { rhs: r, lhs: l }),
                })
            }))
        }

        (DIV_SKILL_KW, DIV_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                int_method(xs, |l, r| {
                    if r == 0 {
                        Err(IE::DivOnZero)
                    } else {
                        match l.overflowing_div(r) {
                            (r, false) => Ok(r),
                            _ => Err(IE::Overflow { rhs: r, lhs: l }),
                        }
                    }
                })
            }))
        }

        (POW_SKILL_KW, POW_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                int_method(xs, |l, r| {
                    let lhs = l;
                    let rhs = if r.is_negative() {
                        r.abs().cast_unsigned()
                    } else {
                        r.cast_unsigned()
                    };
                    match lhs.overflowing_pow(rhs) {
                        (r, false) => Ok(r),
                        _ => Err(IE::Overflow { rhs: r, lhs: l }),
                    }
                })
            }))
        }

        (MOD_SKILL_KW, MOD_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                int_method(xs, |l, r| {
                    if r != 0 {
                        Ok(l % r)
                    } else {
                        Err(IE::ModuloOnZero)
                    }
                })
            }))
        }

        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                float_method(xs, |l, r| Ok(l + r))
            }))
        }

        (SUB_SKILL_KW, SUB_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                float_method(xs, |l, r| Ok(l - r))
            }))
        }

        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                float_method(xs, |l, r| Ok(l * r))
            }))
        }

        (DIV_SKILL_KW, DIV_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                float_method(xs, |l, r| {
                    if r == 0f32 {
                        Err(IE::DivOnZero)
                    } else {
                        Ok(l / r)
                    }
                })
            }))
        }

        (POW_SKILL_KW, POW_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                float_method(xs, |l, r| {
                    if r <= 0f32 {
                        Ok(1f32 / l.powf(r.abs()))
                    } else {
                        Ok(l.powf(r))
                    }
                })
            }))
        }

        (MOD_SKILL_KW, MOD_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                float_method(xs, |l, r| {
                    if r == 0f32 {
                        Err(IE::ModuloOnZero)
                    } else {
                        Ok(l % r)
                    }
                })
            }))
        }

        (NEGATION_SKILL_KW, NEGATION_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [
                    Spanned {
                        node: PExpr::Literal(expr),
                        span,
                    },
                ] => match expr {
                    Primitive::Bool(expr) => Ok(Spanned::new(
                        span.clone(),
                        PExpr::Literal(Primitive::Bool(!expr)),
                    )),
                    _ => Err(IE::OperandTypeMismatch {
                        expected: "BOOL",
                        got: xs.clone(),
                    }),
                },
                _ => Err(IE::FnErrArgumentParity {
                    expected: 1,
                    got: xs.len(),
                }),
            }))
        }

        (AND_SKILL_KW, AND_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| logic_method(xs, |l, r| l && r)))
        }

        (OR_SKILL_KW, OR_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| logic_method(xs, |l, r| l || r)))
        }

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| showable(xs)))
        }

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| showable(xs)))
        }

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| show_str(xs)))
        }

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| showable(xs)))
        }

        (GT_SKILL_KW, GT_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_int(xs, |l, r| l > r)
            }))
        }

        (LT_SKILL_KW, LT_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_int(xs, |l, r| l < r)
            }))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_int(xs, |l, r| l == r)
            }))
        }

        (GEQ_SKILL_KW, GEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_int(xs, |l, r| l >= r)
            }))
        }

        (LEQ_SKILL_KW, LEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_int(xs, |l, r| l <= r)
            }))
        }

        (GT_SKILL_KW, GT_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_float(xs, |l, r| l > r)
            }))
        }

        (LT_SKILL_KW, LT_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_float(xs, |l, r| l < r)
            }))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_float(xs, |l, r| l == r)
            }))
        }

        (GEQ_SKILL_KW, GEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_float(xs, |l, r| l >= r)
            }))
        }

        (LEQ_SKILL_KW, LEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_float(xs, |l, r| l <= r)
            }))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| {
                comparrision_str(xs, |l, r| l == r)
            }))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| logic_method(xs, |l, r| l == r)))
        }

        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [
                    Spanned {
                        node: PExpr::Literal(l),
                        ..
                    },
                    Spanned {
                        node: PExpr::Literal(r),
                        ..
                    },
                ] => match (l, r) {
                    (Primitive::Str(l), Primitive::Str(r)) => Ok(Spanned::empty(PExpr::Literal(
                        Primitive::Str(format!("{l}{r}")),
                    ))),
                    _ => Err(IE::OperandTypeMismatch {
                        expected: "STR",
                        got: xs.clone(),
                    }),
                },
                _ => Err(IE::FnErrArgumentParity {
                    expected: 2,
                    got: xs.len(),
                }),
            }))
        }

        (INDEX_SKILL_KW, INDEX_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [indexee, index] => match (&indexee.node, &index.node) {
                    (PExpr::Literal(Primitive::Str(items)), PExpr::Literal(Primitive::Int(n))) => {
                        let n = *n;
                        let bounds = items.chars().count();
                        if n < 0 || (n as usize) >= bounds {
                            Err(IE::IndexingErrorOutOfBounds {
                                index: n as isize,
                                bounds,
                            })
                        } else {
                            Ok(Spanned::empty(PExpr::Literal(Primitive::Str(
                                items.chars().nth(n as usize).unwrap().to_string(),
                            ))))
                        }
                    }
                    (PExpr::Literal(Primitive::Str(_)), _) => Err(IE::IndexingErrorInvalidType {
                        index: index.clone(),
                        indexee: indexee.clone(),
                    }),
                    _ => Err(IE::IndexingErrorInvalidIndexee {
                        indexee: indexee.clone(),
                    }),
                },
                _ => Err(IE::FnErrArgumentParity {
                    expected: 2,
                    got: xs.len(),
                }),
            }))
        }

        (INDEX_SKILL_KW, INDEX_METHOD_SKILL_KW, Type::Poly(PolyType::List(_))) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [indexee, index] => match (&indexee.node, &index.node) {
                    (PExpr::List(items), PExpr::Literal(Primitive::Int(n))) => {
                        let n = *n;
                        if n < 0 || (n as usize) >= items.len() {
                            Err(IE::IndexingErrorOutOfBounds {
                                index: n as isize,
                                bounds: items.len(),
                            })
                        } else {
                            Ok(items[n as usize].clone())
                        }
                    }
                    (PExpr::List(_), _) => Err(IE::IndexingErrorInvalidType {
                        index: index.clone(),
                        indexee: indexee.clone(),
                    }),
                    _ => Err(IE::IndexingErrorInvalidIndexee {
                        indexee: indexee.clone(),
                    }),
                },
                _ => Err(IE::FnErrArgumentParity {
                    expected: 2,
                    got: xs.len(),
                }),
            }))
        }

        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [
                    Spanned {
                        node: PExpr::Literal(l),
                        ..
                    },
                    Spanned {
                        node: PExpr::Literal(r),
                        ..
                    },
                ] => match (l, r) {
                    (Primitive::Str(l), Primitive::Int(r)) => Ok(Spanned::empty(PExpr::Literal(
                        Primitive::Str(l.repeat(*r as usize)),
                    ))),
                    _ => Err(IE::OperandTypeMismatch {
                        expected: "STR",
                        got: xs.clone(),
                    }),
                },
                _ => Err(IE::FnErrArgumentParity {
                    expected: 2,
                    got: xs.len(),
                }),
            }))
        }
        _ => None,
    }
}

fn show_str<'a>(xs: Vec<Spanned<PExpr<'a>>>) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [
            x @ Spanned {
                node: PExpr::Literal(Primitive::Str(_)),
                ..
            },
        ] => Ok(x.clone()),
        _ => Err(IE::FnErrArgumentParity {
            expected: 1,
            got: xs.len(),
        }),
    }
}

fn showable<'a>(xs: Vec<Spanned<PExpr<'a>>>) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    match xs.as_slice() {
        [x] => Ok(Spanned::new(
            x.span.clone(),
            PExpr::Literal(Primitive::Str(x.node.to_b2())),
        )),
        _ => Err(IE::FnErrArgumentParity {
            expected: 1,
            got: xs.len(),
        }),
    }
}

#[derive(Debug, Clone)]
pub enum MethodImpl<'a> {
    Source(FunctionImplementation<'a>),
    Native(NativeFn),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Frame<'a> {
    pub module: Option<&'a str>,
    pub load_top: Option<usize>,
    pub floor: usize,
    pub reach: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ModuleInfo<'a> {
    aliases: HashMap<&'a str, &'a str>,
    exports: HashSet<(ImportKind, &'a str)>,
    pending_exports: Vec<ExportItem<'a>>,
    dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct GlobalSymbolTable<'a> {
    frame: Frame<'a>,
    call_depth: usize,
    modules: HashMap<&'a str, ModuleInfo<'a>>,
    aliases: HashMap<usize, HashMap<&'a str, &'a str>>,
    current_scope: usize,
    vars: Table<'a, VariableDeclarationAssignment<'a>>,
    fn_decls: Table<'a, FunctionDeclaration<'a>>,
    fn_impls: Table<'a, FunctionImplementation<'a>>,
    native_fns: Table<'a, NativeFnImpl>,
    skill_methods: SymbolTable<'a, MethodImpl<'a>, (Identifier<'a>, &'a str, Type<'a>)>,
    impl_bounds: SymbolTable<'a, Vec<Option<&'a str>>, (Identifier<'a>, Type<'a>)>,
    skill_decls: Table<'a, TraitDecl<'a>>,
    skill_of_method: Table<'a, Identifier<'a>>,
    struct_decls: Table<'a, StructDeclaration<'a>>,
    type_decls: Table<'a, TypeAlias<'a>>,
    enum_decls: Table<'a, EnumDeclaration<'a>>,
    printer: Printer,
    reader: Reader,
    module_root: Rc<PathBuf>,
    module_source: Rc<dyn ModuleSource>,
}

impl<'a> GlobalSymbolTable<'a> {
    pub fn new() -> Self {
        Self {
            frame: Frame::default(),
            call_depth: 0,
            modules: HashMap::new(),
            aliases: HashMap::new(),
            current_scope: 0,
            vars: SymbolTable::new(),
            fn_decls: SymbolTable::new(),
            fn_impls: SymbolTable::new(),
            native_fns: SymbolTable::new(),
            skill_decls: SymbolTable::new(),
            skill_of_method: SymbolTable::new(),
            struct_decls: SymbolTable::new(),
            type_decls: SymbolTable::new(),
            enum_decls: SymbolTable::new(),
            skill_methods: SymbolTable::new(),
            impl_bounds: SymbolTable::new(),
            printer: Printer::stdout(),
            reader: Reader::stdin(),
            module_root: Rc::new(PathBuf::from(".")),
            module_source: Rc::new(FsSource),
        }
    }

    pub fn frame(&self) -> Frame<'a> {
        self.frame
    }

    pub fn call_depth(&self) -> usize {
        self.call_depth
    }

    pub fn enter_call(mut self) -> Self {
        self.call_depth += 1;
        self
    }

    pub fn with_frame(mut self, frame: Frame<'a>) -> Self {
        self.frame = frame;
        self
    }

    pub fn current_scope(&self) -> usize {
        self.current_scope
    }

    pub fn current_module(&self) -> Option<&'a str> {
        self.frame.module
    }

    fn at_module_top(&self) -> bool {
        matches!(
            (self.frame.module, self.frame.load_top),
            (Some(_), Some(top)) if top == self.current_scope
        )
    }

    pub fn decl_scope(&self) -> usize {
        if self.at_module_top() {
            0
        } else {
            self.current_scope
        }
    }

    pub fn declared_name(&self, ident: &'a str) -> Identifier<'a> {
        match self.frame.module {
            Some(module) if self.at_module_top() => Identifier::in_module(module, ident),
            _ => Identifier::local(ident),
        }
    }

    pub fn is_loaded(&self, module: &str) -> bool {
        self.modules.contains_key(module)
    }

    pub fn loaded_key(&self, module: &str) -> Option<&'a str> {
        self.modules.get_key_value(module).map(|(key, _)| *key)
    }

    pub fn with_module_dir(mut self, module: &'a str, dir: PathBuf) -> Self {
        self.modules.entry(module).or_default().dir = Some(dir);
        self
    }

    pub fn home_dir(&self) -> PathBuf {
        self.frame
            .module
            .and_then(|module| self.modules.get(module))
            .and_then(|info| info.dir.clone())
            .unwrap_or_else(|| self.module_root.to_path_buf())
    }

    pub fn mark_loaded(mut self, module: &'a str) -> Self {
        self.modules.entry(module).or_default();
        self
    }

    pub fn bind_alias(mut self, local: &'a str, module: &'a str) -> Self {
        match self.frame.module {
            Some(current) if self.at_module_top() => {
                self.modules
                    .entry(current)
                    .or_default()
                    .aliases
                    .insert(local, module);
            }
            _ => {
                self.aliases
                    .entry(self.current_scope)
                    .or_default()
                    .insert(local, module);
            }
        }
        self
    }

    pub fn lookup_alias(&self, name: &str) -> Option<&'a str> {
        visible_scopes(self.current_scope, self.frame.floor, self.frame.reach)
            .find_map(|s| self.aliases.get(&s).and_then(|m| m.get(name)))
            .or_else(|| {
                self.frame
                    .module
                    .and_then(|m| self.modules.get(m))
                    .and_then(|info| info.aliases.get(name))
            })
            .or_else(|| match self.frame.module {
                None => self.aliases.get(&0).and_then(|m| m.get(name)),
                Some(_) => None,
            })
            .copied()
    }

    pub fn module_alias(&self, module: &str, name: &str) -> Option<&'a str> {
        if !self.is_exported(module, ImportKind::Module, name) {
            return None;
        }
        self.own_alias(module, name)
    }

    fn own_alias(&self, module: &str, name: &str) -> Option<&'a str> {
        self.modules
            .get(module)
            .and_then(|info| info.aliases.get(name))
            .copied()
    }

    pub fn exports_of(&self, module: &str) -> Vec<(ImportKind, &'a str)> {
        let mut exports: Vec<(ImportKind, &'a str)> = self
            .modules
            .get(module)
            .map(|info| info.exports.iter().copied().collect())
            .unwrap_or_default();
        exports.sort_by_key(|(_, name)| *name);
        exports
    }

    pub fn is_exported(&self, module: &str, kind: ImportKind, name: &str) -> bool {
        self.frame.module == Some(module)
            || self
                .modules
                .get(module)
                .is_some_and(|info| info.exports.iter().any(|(k, n)| *k == kind && *n == name))
    }

    fn is_exported_as_any(&self, module: &str, name: &str) -> bool {
        self.frame.module == Some(module)
            || self
                .modules
                .get(module)
                .is_some_and(|info| info.exports.iter().any(|(_, n)| *n == name))
    }

    pub fn queue_exports(mut self, items: Vec<ExportItem<'a>>) -> Result<Self, IE<'a>> {
        match (self.frame.module, self.at_module_top()) {
            (Some(module), true) => {
                self.modules
                    .entry(module)
                    .or_default()
                    .pending_exports
                    .extend(items);
                Ok(self)
            }
            _ => Err(IE::ExportOutsideModule(
                items
                    .into_iter()
                    .next()
                    .map(|item| item.name)
                    .unwrap_or_default(),
            )),
        }
    }

    pub fn commit_exports(mut self, module: &'a str) -> Result<Self, IE<'a>> {
        let pending = self
            .modules
            .get_mut(module)
            .map(|info| std::mem::take(&mut info.pending_exports))
            .unwrap_or_default();
        for item in pending {
            if !self.declares(module, item.kind, item.name.node) {
                return Err(IE::ExportMissingItem {
                    kind: format!("{:?}", item.kind).to_uppercase(),
                    name: item.name,
                });
            }
            self.modules
                .entry(module)
                .or_default()
                .exports
                .insert((item.kind, item.name.node));
        }
        Ok(self)
    }

    fn declares(&self, module: &'a str, kind: ImportKind, name: &'a str) -> bool {
        let id = Identifier::in_module(module, name);
        match kind {
            ImportKind::Variable => self.vars.lookup_exact(id).is_some(),
            ImportKind::Function => {
                self.fn_decls.lookup_exact(id).is_some()
                    || self.fn_impls.lookup_exact(id).is_some()
                    || self.native_fns.lookup_exact(id).is_some()
            }
            ImportKind::Type => {
                self.struct_decls.lookup_exact(id).is_some()
                    || self.enum_decls.lookup_exact(id).is_some()
                    || self.type_decls.lookup_exact(id).is_some()
            }
            ImportKind::Skill => self.skill_decls.lookup_exact(id).is_some(),
            ImportKind::Module => self.own_alias(module, name).is_some(),
        }
    }

    fn exported<'t, T>(
        &self,
        table: &'t Table<'a, T>,
        kind: ImportKind,
        module: &'a str,
        name: &'a str,
    ) -> Option<&'t T> {
        if !self.is_exported(module, kind, name) {
            return None;
        }
        table.lookup_exact(Identifier::in_module(module, name))
    }

    pub fn export_var(
        &self,
        module: &'a str,
        name: &'a str,
    ) -> Option<&VariableDeclarationAssignment<'a>> {
        self.exported(&self.vars, ImportKind::Variable, module, name)
    }

    pub fn export_fn_decl(
        &self,
        module: &'a str,
        name: &'a str,
    ) -> Option<&FunctionDeclaration<'a>> {
        self.exported(&self.fn_decls, ImportKind::Function, module, name)
    }

    pub fn export_fn_impl(
        &self,
        module: &'a str,
        name: &'a str,
    ) -> Option<&FunctionImplementation<'a>> {
        self.exported(&self.fn_impls, ImportKind::Function, module, name)
    }

    pub fn export_native_fn(&self, module: &'a str, name: &'a str) -> Option<NativeFnImpl> {
        self.exported(&self.native_fns, ImportKind::Function, module, name)
            .copied()
    }

    pub fn export_struct_decl(
        &self,
        module: &'a str,
        name: &'a str,
    ) -> Option<&StructDeclaration<'a>> {
        self.exported(&self.struct_decls, ImportKind::Type, module, name)
    }

    pub fn export_enum_decl(&self, module: &'a str, name: &'a str) -> Option<&EnumDeclaration<'a>> {
        self.exported(&self.enum_decls, ImportKind::Type, module, name)
    }

    pub fn export_type_decl(&self, module: &'a str, name: &'a str) -> Option<&TypeAlias<'a>> {
        self.exported(&self.type_decls, ImportKind::Type, module, name)
    }

    pub fn export_skill(&self, module: &'a str, name: &'a str) -> Option<&TraitDecl<'a>> {
        self.exported(&self.skill_decls, ImportKind::Skill, module, name)
    }

    pub fn canonical(&self, path: Path<'a>) -> Identifier<'a> {
        let text = path.as_str();
        let Some((head, rest)) = text.split_once(MODULE_PATH_KW) else {
            return Identifier::local(text);
        };
        let Some(mut module) = self.lookup_alias(head) else {
            return Identifier::local(text);
        };
        let mut rest = rest;
        while let Some((next, tail)) = rest.split_once(MODULE_PATH_KW) {
            match self.module_alias(module, next) {
                Some(target) => {
                    module = target;
                    rest = tail;
                }
                None => return Identifier::local(text),
            }
        }
        match self.is_exported_as_any(module, rest) {
            true => Identifier::in_module(module, rest),
            false => Identifier::local(text),
        }
    }

    pub fn type_name(&self, ident: impl AsIdentifier<'a>) -> Identifier<'a> {
        let name = ident.resolve(self);
        self.lookup_struct_decl(name)
            .map(StructDeclaration::canonical)
            .or_else(|| self.lookup_enum_decl(name).map(EnumDeclaration::canonical))
            .or_else(|| self.lookup_type_decl(name).map(TypeAlias::canonical))
            .unwrap_or(name)
    }

    pub fn with_module_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.module_root = Rc::new(root.into());
        self
    }

    pub fn with_module_source(mut self, source: impl ModuleSource + 'static) -> Self {
        self.module_source = Rc::new(source);
        self
    }

    pub fn module_source(&self) -> &dyn ModuleSource {
        &*self.module_source
    }

    pub fn module_root(&self) -> &FsPath {
        &self.module_root
    }

    pub fn with_printer(mut self, p: Printer) -> Self {
        self.printer = p;
        self
    }

    pub fn with_reader(mut self, r: Reader) -> Self {
        self.reader = r;
        self
    }

    pub fn scope(self) -> Self {
        Self {
            current_scope: self.current_scope + 1,
            ..self
        }
    }

    pub fn drop_scope(mut self) -> Self {
        if self.current_scope == 0 {
            panic!("Cant drop global scope");
        }

        self.aliases.remove(&self.current_scope);
        Self {
            current_scope: self.current_scope - 1,
            vars: self.vars.drop_scope(self.current_scope),
            fn_decls: self.fn_decls.drop_scope(self.current_scope),
            fn_impls: self.fn_impls.drop_scope(self.current_scope),
            native_fns: self.native_fns.drop_scope(self.current_scope),
            skill_decls: self.skill_decls.drop_scope(self.current_scope),
            skill_of_method: self.skill_of_method.drop_scope(self.current_scope),
            struct_decls: self.struct_decls.drop_scope(self.current_scope),
            type_decls: self.type_decls.drop_scope(self.current_scope),
            enum_decls: self.enum_decls.drop_scope(self.current_scope),
            skill_methods: self.skill_methods.drop_scope(self.current_scope),
            impl_bounds: self.impl_bounds.drop_scope(self.current_scope),
            ..self
        }
    }

    pub fn print(&self, s: &str) {
        self.printer.print(s);
    }

    pub fn read_line(&self, prompt: &str) -> Option<String> {
        self.reader.read_line(prompt)
    }

    fn find<'t, T>(&self, table: &'t Table<'a, T>, ident: impl AsIdentifier<'a>) -> Option<&'t T> {
        let name = ident.resolve(self);
        match name.module {
            Some(_) => table.lookup_exact(name),
            None => table.lookup_in(
                self.current_scope,
                self.frame.floor,
                self.frame.reach,
                name,
                self.frame
                    .module
                    .map(|m| Identifier::in_module(m, name.ident)),
            ),
        }
    }

    pub fn lookup_var(
        &self,
        ident: impl AsIdentifier<'a>,
    ) -> Option<&VariableDeclarationAssignment<'a>> {
        self.find(&self.vars, ident)
    }

    pub fn insert_var(mut self, ident: &'a str, var: VariableDeclaration<'a>) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.vars = self.vars.insert(
            slot,
            VariableDeclarationAssignment {
                identifier: var.identifier,
                variable_type: Some(var.variable_type),
                value: Spanned::default(),
            },
        );
        self
    }

    pub fn reassign_var(mut self, ident: &'a str, var: VariableDeclarationAssignment<'a>) -> Self {
        let name = self.canonical(Path::new(ident));
        let qualified = self
            .frame
            .module
            .map(|m| Identifier::in_module(m, name.ident));
        self.vars = self.vars.replace_in(
            self.current_scope,
            self.frame.floor,
            self.frame.reach,
            name,
            qualified,
            var,
        );
        self
    }

    pub fn insert_var_ass(
        mut self,
        ident: &'a str,
        var: VariableDeclarationAssignment<'a>,
    ) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.vars = self.vars.insert(slot, var);
        self
    }

    pub fn lookup_fn_decl(&self, ident: impl AsIdentifier<'a>) -> Option<&FunctionDeclaration<'a>> {
        self.find(&self.fn_decls, ident)
    }

    pub fn insert_fn_decl(self, ident: &'a str, d: FunctionDeclaration<'a>) -> Self {
        self.bind_fn_decl(ident, d)
    }

    pub fn bind_fn_decl(mut self, ident: &'a str, d: FunctionDeclaration<'a>) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.fn_decls = self.fn_decls.insert(slot, d);
        self
    }

    pub fn lookup_fn_impl(
        &self,
        ident: impl AsIdentifier<'a>,
    ) -> Option<&FunctionImplementation<'a>> {
        self.find(&self.fn_impls, ident)
    }

    pub fn insert_fn_impl(self, ident: &'a str, mut d: FunctionImplementation<'a>) -> Self {
        if d.module.is_none() {
            d.module = self.frame.module;
        }
        d.scope = self.decl_scope();
        self.bind_fn_impl(ident, d)
    }

    pub fn bind_fn_impl(mut self, ident: &'a str, d: FunctionImplementation<'a>) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.fn_impls = self.fn_impls.insert(slot, d);
        self
    }

    pub fn lookup_native_fn(&self, ident: impl AsIdentifier<'a>) -> Option<NativeFnImpl> {
        self.find(&self.native_fns, ident).copied()
    }

    pub fn insert_native_fn(mut self, ident: &'a str, f: NativeFnImpl) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.native_fns = self.native_fns.insert(slot, f);
        self
    }

    pub fn lookup_trait_decl(&self, ident: impl AsIdentifier<'a>) -> Option<&TraitDecl<'a>> {
        self.find(&self.skill_decls, ident)
    }

    pub fn lookup_bound_decl(&self, name: &'a str) -> Option<&TraitDecl<'a>> {
        let canonical = name
            .rsplit_once(MODULE_PATH_KW)
            .and_then(|(module, ident)| {
                self.skill_decls
                    .lookup_exact(Identifier::in_module(module, ident))
            });
        match canonical {
            Some(decl) => self.skill_in_scope(decl.canonical()).then_some(decl),
            None => self.lookup_trait_decl(name),
        }
    }

    fn skill_in_scope(&self, skill: Identifier<'a>) -> bool {
        self.skill_decls.any_visible(
            self.current_scope,
            self.frame.floor,
            self.frame.reach,
            |key| key.module.is_none() || key.module == self.frame.module,
            |decl| decl.canonical() == skill,
        )
    }

    pub fn skill_named(&self, name: &'a str) -> Identifier<'a> {
        self.lookup_trait_decl(name)
            .map(TraitDecl::canonical)
            .unwrap_or_else(|| Identifier::local(name))
    }

    pub fn lookup_skill_of_method(&self, method: &'a str) -> Option<Identifier<'a>> {
        self.find(&self.skill_of_method, method).copied()
    }

    pub fn insert_trait_decl(self, ident: &'a str, mut d: TraitDecl<'a>) -> Self {
        d.module = self.declared_name(ident).module;
        self.bind_skill(ident, d)
    }

    pub fn bind_skill(mut self, ident: &'a str, d: TraitDecl<'a>) -> Self {
        let scope = self.decl_scope();
        let skill = d.canonical();
        for (method, ..) in &d.decls {
            let key = self.declared_name(method.node);
            self.skill_of_method = self.skill_of_method.insert((scope, key), skill);
        }
        let key = self.declared_name(ident);
        self.skill_decls = self.skill_decls.insert((scope, key), d);
        self
    }

    pub fn lookup_method_impl(
        &self,
        ident @ (s, m, _): (Identifier<'a>, &'a str, Type<'a>),
    ) -> Option<&MethodImpl<'a>> {
        self.skill_methods
            .lookup_type((self.current_scope, ident))
            .or_else(|| {
                self.skill_methods
                    .lookup_type((self.current_scope, (s, m, Type::sentinel())))
            })
    }

    pub fn insert_method_impl(
        mut self,
        ident: (Identifier<'a>, &'a str, Type<'a>),
        d: MethodImpl<'a>,
    ) -> Self {
        let scope = self.decl_scope();
        self.skill_methods = self.skill_methods.insert_type((scope, ident), d);
        self
    }

    pub fn lookup_impl_bounds(
        &self,
        key: (Identifier<'a>, Type<'a>),
    ) -> Option<&Vec<Option<&'a str>>> {
        self.impl_bounds.lookup_type((self.current_scope, key))
    }

    pub fn insert_impl_bounds(
        mut self,
        key: (Identifier<'a>, Type<'a>),
        bounds: Vec<Option<&'a str>>,
    ) -> Self {
        let scope = self.decl_scope();
        self.impl_bounds = self.impl_bounds.insert_type((scope, key), bounds);
        self
    }

    pub fn lookup_struct_decl(
        &self,
        ident: impl AsIdentifier<'a>,
    ) -> Option<&StructDeclaration<'a>> {
        self.find(&self.struct_decls, ident)
    }

    pub fn insert_struct_decl(self, ident: &'a str, mut d: StructDeclaration<'a>) -> Self {
        d.module = self.declared_name(ident).module;
        self.bind_struct_decl(ident, d)
    }

    pub fn bind_struct_decl(mut self, ident: &'a str, d: StructDeclaration<'a>) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.struct_decls = self.struct_decls.insert(slot, d);
        self
    }

    pub fn lookup_type_decl(&self, ident: impl AsIdentifier<'a>) -> Option<&TypeAlias<'a>> {
        self.find(&self.type_decls, ident)
    }

    pub fn insert_type_decl(self, ident: &'a str, mut d: TypeAlias<'a>) -> Self {
        d.module = self.declared_name(ident).module;
        self.bind_type_decl(ident, d)
    }

    pub fn bind_type_decl(mut self, ident: &'a str, d: TypeAlias<'a>) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.type_decls = self.type_decls.insert(slot, d);
        self
    }

    pub fn lookup_enum_decl(&self, ident: impl AsIdentifier<'a>) -> Option<&EnumDeclaration<'a>> {
        self.find(&self.enum_decls, ident)
    }

    pub fn insert_enum_decl(self, ident: &'a str, mut d: EnumDeclaration<'a>) -> Self {
        d.module = self.declared_name(ident).module;
        self.bind_enum_decl(ident, d)
    }

    pub fn bind_enum_decl(mut self, ident: &'a str, d: EnumDeclaration<'a>) -> Self {
        let slot = (self.decl_scope(), self.declared_name(ident));
        self.enum_decls = self.enum_decls.insert(slot, d);
        self
    }

    pub fn lookup_type(&self, ident: &'a str) -> Option<Type<'a>> {
        self.lookup_type_decl(ident)
            .map(AsB2Type::as_b2_type)
            .or_else(|| self.lookup_struct_decl(ident).map(AsB2Type::as_b2_type))
            .or_else(|| self.lookup_fn_decl(ident).map(AsB2Type::as_b2_type))
    }

    pub fn ident_is_available(&self, ident: &'a str) -> Result<(), String> {
        if let Some(var) = self.lookup_var(ident) {
            return Err(format!(
                "Variable: {ident} already exists with value {}, and type {}",
                var.value.node.to_b2(),
                var.variable_type
                    .as_ref()
                    .map(|t| t.node.clone())
                    .unwrap_or_default()
                    .to_b2()
            ));
        }

        if let Some(_) = self.lookup_fn_decl(ident) {
            return Err(format!("Function declaration: {ident} already exists",));
        }

        if let Some(_) = self.lookup_struct_decl(ident) {
            return Err(format!("Structure declaration: {ident} already exists",));
        }

        if let Some(typ) = self.lookup_type_decl(ident) {
            return Err(format!(
                "Type declaration: {ident} already exists with type {}",
                typ.as_b2_type().to_b2()
            ));
        }

        if let Some(_) = self.lookup_enum_decl(ident) {
            return Err(format!("Type declaration: {ident} already exists.",));
        }

        Ok(())
    }
}

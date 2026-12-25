use std::rc::Rc;

use common::{
    AsB2Type, ToB2, consts::skills::{
        ADD_METHOD_SKILL_KW, ADD_SKILL_KW, AND_METHOD_SKILL_KW, AND_SKILL_KW, DIV_METHOD_SKILL_KW, DIV_SKILL_KW, EQ_METHOD_SKILL_KW, EQ_SKILL_KW, GEQ_METHOD_SKILL_KW, GEQ_SKILL_KW, GT_METHOD_SKILL_KW, GT_SKILL_KW, LEN_METHOD_SKILL_KW, LEN_SKILL_KW, LEQ_METHOD_SKILL_KW, LEQ_SKILL_KW, LT_METHOD_SKILL_KW, LT_SKILL_KW, MOD_METHOD_SKILL_KW, MOD_SKILL_KW, MUL_METHOD_SKILL_KW, MUL_SKILL_KW, NEGATION_METHOD_SKILL_KW, NEGATION_SKILL_KW, OR_METHOD_SKILL_KW, OR_SKILL_KW, POW_METHOD_SKILL_KW, POW_SKILL_KW, PRINT_METHOD_SKILL_KW, PRINT_SKILL_KW, SUB_METHOD_SKILL_KW, SUB_SKILL_KW,
    }, spanned::{Span, Spanned}, symbol_table::SymbolTable, types::{MonoType, PolyType, Type},
};
use parser::{
    common::primitive::Primitive,
    pexpr::PExpr,
    pstmt::{
        decls::variants::{
            EnumDeclaration, FunctionDeclaration, StructDeclaration, TraitDecl, TypeAlias,
            VariableDeclaration, VariableDeclarationAssignment,
        },
        impls::FunctionImplementation,
    },
};

use crate::interpreter::{gstate::IE, native::{NativeFnImpl, enum_equality, enum_show, list_show, tuple_show}};

use super::native::load_prelude;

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
    key: (&str, &str, Type<'a>),
) -> Option<MethodImpl<'a>> {
    match key {
        (LEN_SKILL_KW, LEN_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [Spanned { node: PExpr::Literal(Primitive::Str(s)), .. }] => Ok(Spanned::empty(PExpr::Literal(Primitive::Int(s.chars().count() as i32)))),
                _ => Err(IE::FnErrArgumentParity { expected: 1, got: xs.len() })
            }))
        },
        (LEN_SKILL_KW, LEN_METHOD_SKILL_KW, Type::Poly(PolyType::List(_))) => {
            Some(MethodImpl::Native(|_, xs| match xs.as_slice() {
                [Spanned { node: PExpr::List(xs), .. }] => Ok(Spanned::empty(PExpr::Literal(Primitive::Int(xs.len() as i32)))),
                _ => Err(IE::FnErrArgumentParity { expected: 1, got: xs.len() })
            }))
        },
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

        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| {
            int_method(xs, |l, r| match l.overflowing_add(r) {
                (r, false) => Ok(r),
                _ => Err(IE::Overflow { rhs: r, lhs: l }),
            })
        })),
        (SUB_SKILL_KW, SUB_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| {
            int_method(xs, |l, r| match l.overflowing_sub(r) {
                (r, false) => Ok(r),
                _ => Err(IE::Overflow { rhs: r, lhs: l }),
            })
        })),

        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| {
            int_method(xs, |l, r| match l.overflowing_mul(r) {
                (r, false) => Ok(r),
                _ => Err(IE::Overflow { rhs: r, lhs: l }),
            })
        })),

        (DIV_SKILL_KW, DIV_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| {
            int_method(xs, |l, r| match l.overflowing_div(r) {
                (r, false) => Ok(r),
                _ => Err(IE::Overflow { rhs: r, lhs: l }),
            })
        })),

        (POW_SKILL_KW, POW_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| {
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
        })),

        (MOD_SKILL_KW, MOD_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| {
            int_method(xs, |l, r| {
                if r != 0 {
                    Ok(l % r)
                } else {
                    Err(IE::ModuloOnZero)
                }
            })
        })),

        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| float_method(xs, |l, r| Ok(l + r))))
        },

        (SUB_SKILL_KW, SUB_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| float_method(xs, |l, r| Ok(l - r))))
        },

        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| float_method(xs, |l, r| Ok(l * r))))
        },

        (DIV_SKILL_KW, DIV_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => Some(MethodImpl::Native(|_, xs| {
            float_method(xs, |l, r| {
                if r == 0f32 {
                    Err(IE::DivOnZero)
                } else {
                    Ok(l / r)
                }
            })
        })),

        (POW_SKILL_KW, POW_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => Some(MethodImpl::Native(|_, xs| {
            float_method(xs, |l, r| {
                if r <= 0f32 {
                    Ok(1f32 / l.powf(r.abs()))
                } else {
                    Ok(l.powf(r))
                }
            })
        })),

        (MOD_SKILL_KW, MOD_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => Some(MethodImpl::Native(|_, xs| {
            float_method(xs, |l, r| {
                if r == 0f32 {
                    Err(IE::ModuloOnZero)
                } else {
                    Ok(l % r)
                }
            })
        })),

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
        },

        (AND_SKILL_KW, AND_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| logic_method(xs, |l, r| l && r)))
        },

        (OR_SKILL_KW, OR_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => {
            Some(MethodImpl::Native(|_, xs| logic_method(xs, |l, r| l || r)))
        },

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Bool)) => Some(MethodImpl::Native(|_, xs| showable(xs))),

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => Some(MethodImpl::Native(|_, xs| showable(xs))),

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => Some(MethodImpl::Native(|_, xs| show_str(xs))),

        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => Some(MethodImpl::Native(|_, xs| showable(xs))),

        (GT_SKILL_KW, GT_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_int(xs, |l, r| l > r)))
        }

        (LT_SKILL_KW, LT_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_int(xs, |l, r| l < r)))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_int(xs, |l, r| l == r)))
        }

        (GEQ_SKILL_KW, GEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_int(xs, |l, r| l >= r)))
        }

        (LEQ_SKILL_KW, LEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Int)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_int(xs, |l, r| l <= r)))
        }

        (GT_SKILL_KW, GT_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_float(xs, |l, r| l > r)))
        }

        (LT_SKILL_KW, LT_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_float(xs, |l, r| l < r)))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_float(xs, |l, r| l == r)))
        }

        (GEQ_SKILL_KW, GEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_float(xs, |l, r| l >= r)))
        }

        (LEQ_SKILL_KW, LEQ_METHOD_SKILL_KW, Type::Mono(MonoType::Float)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_float(xs, |l, r| l <= r)))
        }

        (EQ_SKILL_KW, EQ_METHOD_SKILL_KW, Type::Mono(MonoType::Str)) => {
            Some(MethodImpl::Native(|_, xs| comparrision_str(xs, |l, r| l == r)))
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

#[derive(Debug, Clone)]
pub struct GlobalSymbolTable<'a> {
    current_scope: usize,
    vars: SymbolTable<'a, VariableDeclarationAssignment<'a>>,
    fn_decls: SymbolTable<'a, FunctionDeclaration<'a>>,
    fn_impls: SymbolTable<'a, FunctionImplementation<'a>>,
    native_fns: SymbolTable<'a, NativeFnImpl>,
    skill_methods: SymbolTable<'a, MethodImpl<'a>, (&'a str, &'a str, Type<'a>)>,
    impl_bounds: SymbolTable<'a, Vec<Option<&'a str>>, (&'a str, Type<'a>)>,
    skill_decls: SymbolTable<'a, TraitDecl<'a>>,
    skill_of_method: SymbolTable<'a, &'a str>,
    struct_decls: SymbolTable<'a, StructDeclaration<'a>>,
    type_decls: SymbolTable<'a, TypeAlias<'a>>,
    enum_decls: SymbolTable<'a, EnumDeclaration<'a>>,
    printer: Printer,
    reader: Reader,
}

impl<'a> GlobalSymbolTable<'a> {
    pub fn new() -> Self {
        Self {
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
        }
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

    pub fn drop_scope(self) -> Self {
        if self.current_scope == 0 {
            panic!("Cant drop global scope");
        }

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
            printer: self.printer,
            reader: self.reader,
        }
    }

    pub fn print(&self, s: &str) {
        self.printer.print(s);
    }

    pub fn read_line(&self, prompt: &str) -> Option<String> {
        self.reader.read_line(prompt)
    }

    pub fn lookup_var(&self, ident: &'a str) -> Option<&VariableDeclarationAssignment<'a>> {
        self.vars.lookup((self.current_scope, ident))
    }

    pub fn insert_var(mut self, ident: &'a str, var: VariableDeclaration<'a>) -> Self {
        self.vars = self.vars.insert(
            (self.current_scope, ident),
            VariableDeclarationAssignment {
                identifier: var.identifier,
                variable_type: Some(var.variable_type),
                value: Spanned::default(),
            },
        );
        self
    }

    pub fn reassign_var(
        mut self,
        ident: &'a str,
        var: VariableDeclarationAssignment<'a>,
    ) -> Self {
        self.vars = self.vars.replace((self.current_scope, ident), var);
        self
    }

    pub fn insert_var_ass(
        mut self,
        ident: &'a str,
        var: VariableDeclarationAssignment<'a>,
    ) -> Self {
        self.vars = self.vars.insert((self.current_scope, ident), var);
        self
    }

    pub fn lookup_fn_decl(&self, ident: &'a str) -> Option<&FunctionDeclaration<'a>> {
        self.fn_decls.lookup((self.current_scope, ident))
    }

    pub fn insert_fn_decl(mut self, ident: &'a str, d: FunctionDeclaration<'a>) -> Self {
        self.fn_decls = self.fn_decls.insert((self.current_scope, ident), d);
        self
    }

    pub fn lookup_fn_impl(&self, ident: &'a str) -> Option<&FunctionImplementation<'a>> {
        self.fn_impls.lookup((self.current_scope, ident))
    }

    pub fn insert_fn_impl(mut self, ident: &'a str, d: FunctionImplementation<'a>) -> Self {
        self.fn_impls = self.fn_impls.insert((self.current_scope, ident), d);
        self
    }

    pub fn lookup_native_fn(&self, ident: &'a str) -> Option<NativeFnImpl> {
        self.native_fns.lookup((self.current_scope, ident)).copied()
    }

    pub fn insert_native_fn(mut self, ident: &'a str, f: NativeFnImpl) -> Self {
        self.native_fns = self.native_fns.insert((self.current_scope, ident), f);
        self
    }

    pub fn lookup_trait_decl(&self, ident: &'a str) -> Option<&TraitDecl<'a>> {
        self.skill_decls.lookup_type((self.current_scope, ident))
    }

    pub fn lookup_skill_of_method(&self, method: &'a str) -> Option<&'a str> {
        self.skill_of_method
            .lookup((self.current_scope, method))
            .copied()
    }

    pub fn insert_trait_decl(mut self, ident: &'a str, d: TraitDecl<'a>) -> Self {
        for (method, ..) in &d.decls {
            self.skill_of_method = self
                .skill_of_method
                .insert((self.current_scope, method.node), ident);
        }
        self.skill_decls = self.skill_decls.insert_type((self.current_scope, ident), d);
        self
    }

    pub fn lookup_method_impl(
        &self,
        ident @ (s, m, _): (&'a str, &'a str, Type<'a>),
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
        ident: (&'a str, &'a str, Type<'a>),
        d: MethodImpl<'a>,
    ) -> Self {
        self.skill_methods = self
            .skill_methods
            .insert_type((self.current_scope, ident), d);
        self
    }

    pub fn lookup_impl_bounds(
        &self,
        key: (&'a str, Type<'a>),
    ) -> Option<&Vec<Option<&'a str>>> {
        self.impl_bounds.lookup_type((self.current_scope, key))
    }

    pub fn insert_impl_bounds(
        mut self,
        key: (&'a str, Type<'a>),
        bounds: Vec<Option<&'a str>>,
    ) -> Self {
        self.impl_bounds = self.impl_bounds.insert_type((self.current_scope, key), bounds);
        self
    }

    pub fn lookup_struct_decl(&self, ident: &'a str) -> Option<&StructDeclaration<'a>> {
        self.struct_decls.lookup((self.current_scope, ident))
    }

    pub fn insert_struct_decl(mut self, ident: &'a str, d: StructDeclaration<'a>) -> Self {
        self.struct_decls = self.struct_decls.insert((self.current_scope, ident), d);
        self
    }

    pub fn lookup_type_decl(&self, ident: &'a str) -> Option<&TypeAlias<'a>> {
        self.type_decls.lookup((self.current_scope, ident))
    }

    pub fn insert_type_decl(mut self, ident: &'a str, d: TypeAlias<'a>) -> Self {
        self.type_decls = self.type_decls.insert((self.current_scope, ident), d);
        self
    }

    pub fn lookup_enum_decl(&self, ident: &'a str) -> Option<&EnumDeclaration<'a>> {
        self.enum_decls.lookup((self.current_scope, ident))
    }

    pub fn insert_enum_decl(mut self, ident: &'a str, d: EnumDeclaration<'a>) -> Self {
        self.enum_decls = self.enum_decls.insert((self.current_scope, ident), d);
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

use common::{
    AsB2Type, ToB2, consts::skills::{
        ADD_METHOD_SKILL_KW, ADD_SKILL_KW, AND_METHOD_SKILL_KW, AND_SKILL_KW, DIV_METHOD_SKILL_KW, DIV_SKILL_KW, GT_METHOD_SKILL_KW, GT_SKILL_KW, MOD_METHOD_SKILL_KW, MOD_SKILL_KW, MUL_METHOD_SKILL_KW, MUL_SKILL_KW, NEGATION_METHOD_SKILL_KW, NEGATION_SKILL_KW, OR_METHOD_SKILL_KW, OR_SKILL_KW, POW_METHOD_SKILL_KW, POW_SKILL_KW, PRINT_METHOD_SKILL_KW, PRINT_SKILL_KW, SUB_METHOD_SKILL_KW, SUB_SKILL_KW,
    }, spanned::{Span, Spanned}, symbol_table::SymbolTable, types::Type,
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

use crate::interpreter::gstate::IE;

type NativeKey<'a> = (&'a str, &'a str, Type<'a>);

type NativeFn = for<'a> fn(Vec<Spanned<PExpr<'a>>>) -> Result<Spanned<PExpr<'a>>, IE<'a>>;

fn float_method<'a>(
    xs: Vec<Spanned<PExpr<'a>>>,
    f: impl Fn(f32, f32) -> f32,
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
                    PExpr::Literal(Primitive::Float(f((*l) as f32, *r))),
                )),
                (Primitive::Float(l), Primitive::Int(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Float(f(*l, (*r) as f32))),
                )),
                (Primitive::Float(l), Primitive::Float(r)) => Ok(Spanned::new(
                    span,
                    PExpr::Literal(Primitive::Float(f(*l, *r))),
                )),
                _ => unreachable!(
                    "Subtracting {:?} and {:?} should be checked before reaching this",
                    l, r
                ),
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
    f: impl Fn(i32, i32) -> i32,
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
                    PExpr::Literal(Primitive::Int(f(*l, *r))),
                )),
                _ => unreachable!(
                    "Subtracting {:?} and {:?} should be checked before reaching this",
                    l, r
                ),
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
                _ => unreachable!("{:?} and {:?} should be checked before reaching this", l, r),
            }
        }
        _ => Err(IE::FnErrArgumentParity {
            expected: 2,
            got: xs.len(),
        }),
    }
}

pub fn native(gst: GlobalSymbolTable) -> GlobalSymbolTable {
    gst.insert_method_impl(
        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| l + r)),
    )
    .insert_method_impl(
        (SUB_SKILL_KW, SUB_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| l + r)),
    )
    .insert_method_impl(
        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| l * r)),
    )
    .insert_method_impl(
        (DIV_SKILL_KW, DIV_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| l / r)),
    )
    .insert_method_impl(
        (POW_SKILL_KW, POW_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| if r.is_negative() {
            1 / l.pow(r.abs() as u32)
        } else {
            l.pow(r as u32)
        })),
    )
    .insert_method_impl(
        (MOD_SKILL_KW, MOD_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| l % r)),
    ).insert_method_impl(
        (GT_SKILL_KW, GT_METHOD_SKILL_KW, Type::int()),
        MethodImpl::Native(|xs| int_method(xs, |l, r| l % r)),
    ).insert_method_impl(
        (ADD_SKILL_KW, ADD_METHOD_SKILL_KW, Type::float()),
        MethodImpl::Native(|xs| float_method(xs, |l, r| l + r)),
    )
    .insert_method_impl(
        (SUB_SKILL_KW, SUB_METHOD_SKILL_KW, Type::float()),
        MethodImpl::Native(|xs| float_method(xs, |l, r| l + r)),
    )
    .insert_method_impl(
        (MUL_SKILL_KW, MUL_METHOD_SKILL_KW, Type::float()),
        MethodImpl::Native(|xs| float_method(xs, |l, r| l * r)),
    )
    .insert_method_impl(
        (DIV_SKILL_KW, DIV_METHOD_SKILL_KW, Type::float()),
        MethodImpl::Native(|xs| float_method(xs, |l, r| l / r)),
    )
    .insert_method_impl(
        (POW_SKILL_KW, POW_METHOD_SKILL_KW, Type::float()),
        MethodImpl::Native(|xs| float_method(xs, |l, r| if r <= 0f32 {
            1f32 / l.powf(r.abs())
        } else {
            l.powf(r)
        })),
    )
    .insert_method_impl(
        (MOD_SKILL_KW, MOD_METHOD_SKILL_KW, Type::float()),
        MethodImpl::Native(|xs| float_method(xs, |l, r| l % r)),
    )

    .insert_method_impl(
        (NEGATION_SKILL_KW, NEGATION_METHOD_SKILL_KW, Type::bool()),
        MethodImpl::Native(|xs| match xs.as_slice() {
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
                _ => unreachable!(
                    "Negation on {:?} should be checked before reaching this",
                    expr,
                ),
            },
            _ => Err(IE::FnErrArgumentParity {
                expected: 1,
                got: xs.len(),
            }),
        }),
    )
    .insert_method_impl(
        (AND_SKILL_KW, AND_METHOD_SKILL_KW, Type::bool()),
        MethodImpl::Native(|xs| logic_method(xs, |l, r| l && r)),
    )
    .insert_method_impl(
        (OR_SKILL_KW, OR_METHOD_SKILL_KW, Type::bool()),
        MethodImpl::Native(|xs| logic_method(xs, |l, r| l || r)),
    )
    .insert_method_impl(
        (PRINT_SKILL_KW, PRINT_METHOD_SKILL_KW, Type::sentinel()),
        MethodImpl::Native(showable)
    )
}

fn showable<'a>(xs: Vec<Spanned<PExpr<'a>>>) -> Result<Spanned<PExpr<'a>>, IE<'a>> {
    Ok(xs.into_iter().fold(Spanned::empty(PExpr::Nil), |acc, c| {
        match acc.node {
            PExpr::Literal(Primitive::Str(s)) => Spanned::new(c.span, PExpr::Literal(Primitive::Str(format!("{}, {}", s, c.node.to_b2())))),
            PExpr::Nil => Spanned::new(c.span, PExpr::Literal(Primitive::Str(c.node.to_b2()))),
            _ => unreachable!()
        }
    }))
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
    skill_methods: SymbolTable<'a, MethodImpl<'a>, (&'a str, &'a str, Type<'a>)>,
    skill_decls: SymbolTable<'a, TraitDecl<'a>>,
    struct_decls: SymbolTable<'a, StructDeclaration<'a>>,
    type_decls: SymbolTable<'a, TypeAlias<'a>>,
    enum_decls: SymbolTable<'a, EnumDeclaration<'a>>,
}

impl<'a> GlobalSymbolTable<'a> {
    pub fn new() -> Self {
        Self {
            current_scope: 0,
            vars: SymbolTable::new(),
            fn_decls: SymbolTable::new(),
            fn_impls: SymbolTable::new(),
            skill_decls: SymbolTable::new(),
            struct_decls: SymbolTable::new(),
            type_decls: SymbolTable::new(),
            enum_decls: SymbolTable::new(),
            skill_methods: SymbolTable::new(),
        }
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
            skill_decls: self.skill_decls.drop_scope(self.current_scope),
            struct_decls: self.struct_decls.drop_scope(self.current_scope),
            type_decls: self.type_decls.drop_scope(self.current_scope),
            enum_decls: self.enum_decls.drop_scope(self.current_scope),
            skill_methods: self.skill_methods.drop_scope(self.current_scope),
        }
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

    pub fn lookup_trait_decl(&self, ident: &'a str) -> Option<&TraitDecl<'a>> {
        self.skill_decls.lookup_type((self.current_scope, ident))
    }

    pub fn insert_trait_decl(mut self, ident: &'a str, d: TraitDecl<'a>) -> Self {
        self.skill_decls = self.skill_decls.insert_type((self.current_scope, ident), d);
        self
    }

    pub fn lookup_method_impl(
        &self,
        ident@(s, m, _): (&'a str, &'a str, Type<'a>),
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

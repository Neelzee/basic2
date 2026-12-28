use std::collections::HashMap;

use common::{spanned::Spanned, types::Type};

use crate::{
    common::binop::BinOp,
    pexpr::PExpr,
    pstmt::{
        decls::{
            Decl,
            variants::{
                EnumDeclaration, FunctionDeclaration, ListUnpacking, StructUnpacking,
                TupleUnpacking, VariableDeclaration, VariableDeclarationAssignment,
            },
        },
        impls::Impl,
        when_match::WhenMatch,
    },
};

pub mod decls;
pub mod impls;
mod parser;
pub mod when_match;

type FunImplComps<'a> = (
    // Identifier
    Spanned<&'a str>,
    // Arguments with optional defaults
    Vec<(Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)>,
    // Function body
    Vec<PStmt<'a>>,
);
pub type FunDeclComps<'a> = (
    // Identifier
    Spanned<&'a str>,
    // Generics with restrictions
    Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
    // Parameters
    Vec<Spanned<Type<'a>>>,
    // Optional return type
    Option<Spanned<Type<'a>>>,
);

#[derive(Debug, PartialEq, Clone)]
pub enum PStmt<'a> {
    Decl(Decl<'a>),
    Impl(Impl<'a>),
    Import(Import<'a>),
    Export(Export<'a>),
    VariableReassignment {
        ident: Spanned<&'a str>,
        reassignment: Option<Spanned<BinOp>>,
        new_value: Spanned<PExpr<'a>>,
    },
    ListReassignment {
        ident: Spanned<&'a str>,
        indices: Vec<Spanned<PExpr<'a>>>,
        reassignment: Option<Spanned<BinOp>>,
        new_value: Spanned<PExpr<'a>>,
    },
    If {
        condition: Spanned<PExpr<'a>>,
        body: Vec<Self>,
    },
    While {
        condition: Spanned<PExpr<'a>>,
        body: Vec<Self>,
    },
    Block {
        body: Vec<Self>,
    },
    FunctionInvocation {
        ident: Spanned<&'a str>,
        arguments: Vec<Spanned<PExpr<'a>>>,
    },
    MethodInvocation {
        ident: Spanned<&'a str>,
        arguments: Vec<Spanned<PExpr<'a>>>,
        receiver: Spanned<PExpr<'a>>,
        skill: Option<Spanned<&'a str>>,
    },
    Break,
    Continue,
    Return {
        value: Option<Spanned<PExpr<'a>>>,
    },
    For {
        start_stmt: VariableDeclarationAssignment<'a>,
        condition: Spanned<PExpr<'a>>,
        incrementer: VariableDeclarationAssignment<'a>,
        body: Vec<Self>,
    },
    StructFieldReassignment {
        ident: Spanned<&'a str>,
        field: Spanned<&'a str>,
        reassignment: Option<Spanned<BinOp>>,
        new_value: Spanned<PExpr<'a>>,
    },
    WhenStatement {
        expr: Spanned<PExpr<'a>>,
        branches: Vec<(WhenMatch<'a>, Vec<Self>)>,
    },
    ByInstinct,
}

#[derive(Debug, PartialEq, Eq, Hash, Clone, Copy)]
pub enum ImportKind {
    Variable,
    Function,
    Type,
    Skill,
    Module,
}

#[derive(Debug, PartialEq, Clone)]
pub enum ImportItem<'a> {
    Item {
        kind: ImportKind,
        name: Spanned<&'a str>,
        rename: Option<Spanned<&'a str>>,
    },
    Nested(Import<'a>),
}

#[derive(Debug, PartialEq, Clone)]
pub struct ExportItem<'a> {
    pub kind: ImportKind,
    pub name: Spanned<&'a str>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Export<'a> {
    pub items: Vec<ExportItem<'a>>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Import<'a> {
    Total {
        module: Spanned<&'a str>,
        rename: Option<Spanned<&'a str>>,
    },
    Partial {
        module: Spanned<&'a str>,
        items: Vec<ImportItem<'a>>,
    },
    Greedy {
        module: Spanned<&'a str>,
    },
}

impl<'a> Import<'a> {
    pub fn module(&self) -> &str {
        match self {
            Self::Total { module, .. } | Self::Partial { module, .. } | Self::Greedy { module } => {
                module.node
            }
        }
    }

    pub fn path(&self) -> String {
        format!("{}.b2", self.module().replace(".", "/"))
    }
}

impl<'a> PStmt<'a> {
    pub fn as_decl(self) -> Option<Decl<'a>> {
        match self {
            Self::Decl(d) => Some(d),
            _ => None,
        }
    }

    pub fn as_impl(self) -> Option<Impl<'a>> {
        match self {
            Self::Impl(i) => Some(i),
            _ => None,
        }
    }

    pub fn new_var_decl(identifier: Spanned<&'a str>, variable_type: Spanned<Type<'a>>) -> Self {
        Self::Decl(Decl::VarDecl(VariableDeclaration {
            identifier,
            variable_type,
        }))
    }

    pub fn new_var_decl_ass(
        identifier: Spanned<&'a str>,
        variable_type: Option<Spanned<Type<'a>>>,
        value: Spanned<PExpr<'a>>,
    ) -> Self {
        Self::Decl(Decl::VarDeclAss(VariableDeclarationAssignment {
            identifier,
            variable_type,
            value,
        }))
    }

    pub fn new_fn_decl(
        identifier: Spanned<&'a str>,
        parameters: Vec<Spanned<Type<'a>>>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        return_type: Option<Spanned<Type<'a>>>,
    ) -> Self {
        Self::Decl(Decl::FnDecl(FunctionDeclaration {
            identifier,
            parameters,
            generics,
            return_type,
        }))
    }

    pub fn new_fn_impl(
        identifier: Spanned<&'a str>,
        parameters: Vec<(Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)>,
        body: Vec<Self>,
    ) -> Self {
        Self::Impl(Impl::new_fn(identifier, parameters, body))
    }

    pub fn new_struct_decl(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        fields: HashMap<Spanned<&'a str>, Spanned<Type<'a>>>,
    ) -> Self {
        Self::Decl(Decl::new_struct(identifier, generics, fields))
    }

    pub fn new_type_alias(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        b2_type: Spanned<Type<'a>>,
    ) -> Self {
        Self::Decl(Decl::new_type(identifier, generics, b2_type))
    }

    pub fn new_tuple_unpack(identifiers: Vec<Spanned<&'a str>>, value: Spanned<PExpr<'a>>) -> Self {
        Self::Decl(Decl::TupUnpk(TupleUnpacking { identifiers, value }))
    }

    pub fn new_list_unpack(
        identifiers: Vec<Spanned<&'a str>>,
        remainder: Option<Spanned<&'a str>>,
        value: Spanned<PExpr<'a>>,
    ) -> Self {
        Self::Decl(Decl::LstUnpk(ListUnpacking {
            identifiers,
            remainder,
            value,
        }))
    }

    pub fn new_struct_unpack(
        identifiers: Vec<(Option<Spanned<&'a str>>, Spanned<&'a str>)>,
        value: Spanned<PExpr<'a>>,
    ) -> Self {
        Self::Decl(Decl::StrUnpk(StructUnpacking { identifiers, value }))
    }

    pub fn new_enum_decl(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        enumerations: Vec<(Spanned<&'a str>, Vec<Spanned<Type<'a>>>)>,
    ) -> Self {
        Self::Decl(Decl::EnumDecl(EnumDeclaration::new(
            identifier,
            generics,
            enumerations,
        )))
    }

    pub fn new_trait_impl(
        type_identifier: Spanned<Type<'a>>,
        head_bounds: Vec<Option<Spanned<&'a str>>>,
        trait_identifier: Spanned<&'a str>,
        skill_generics: Vec<Spanned<Type<'a>>>,
        body: Vec<PStmt<'a>>,
    ) -> Self {
        Self::Impl(Impl::new_trait(
            type_identifier,
            head_bounds,
            trait_identifier,
            skill_generics,
            body,
        ))
    }

    pub fn new_trait_decl(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        prerequisites: Vec<Spanned<&'a str>>,
        decls: Vec<FunDeclComps<'a>>,
        impls: Vec<FunImplComps<'a>>,
    ) -> Self {
        Self::Decl(Decl::new_trait(
            identifier,
            generics,
            prerequisites,
            decls,
            impls,
        ))
    }
}

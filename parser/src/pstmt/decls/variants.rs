use crate::{
    pexpr::PExpr,
    pstmt::{FunDeclComps, FunImplComps},
    ptypes::TypeParser,
};
use common::{
    AsB2Type,
    identifier::Identifier,
    spanned::Spanned,
    types::{MonoType, PolyType, Type},
};
use std::collections::HashMap;

#[derive(Debug, PartialEq, Clone)]
pub struct VariableDeclaration<'a> {
    pub identifier: Spanned<&'a str>,
    pub variable_type: Spanned<Type<'a>>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct TupleUnpacking<'a> {
    pub identifiers: Vec<Spanned<&'a str>>,
    pub value: Spanned<PExpr<'a>>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct StructUnpacking<'a> {
    pub identifiers: Vec<(Option<Spanned<&'a str>>, Spanned<&'a str>)>,
    pub value: Spanned<PExpr<'a>>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ListUnpacking<'a> {
    pub identifiers: Vec<Spanned<&'a str>>,
    pub remainder: Option<Spanned<&'a str>>,
    pub value: Spanned<PExpr<'a>>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct VariableDeclarationAssignment<'a> {
    pub identifier: Spanned<&'a str>,
    pub variable_type: Option<Spanned<Type<'a>>>,
    pub value: Spanned<PExpr<'a>>,
}

/* NOTE: Should I turn this into an enum, and have the builtins be specific
  enums? Like PRINT, LEN, etc?
*/
#[derive(Debug, PartialEq, Clone)]
pub struct FunctionDeclaration<'a> {
    pub identifier: Spanned<&'a str>,
    pub parameters: Vec<Spanned<Type<'a>>>,
    pub generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
    pub return_type: Option<Spanned<Type<'a>>>,
}

impl<'a> AsB2Type<'a> for FunctionDeclaration<'a> {
    fn as_b2_type(&self) -> Type<'a> {
        match self.parameters.first() {
            Some(input) => {
                let mut pars = vec![input.clone()];
                let mut parameters = self.parameters.clone();
                pars.append(&mut parameters);
                pars.push(self.return_type.clone().unwrap_or_default());
                TypeParser::fold_funs(pars).unwrap_or(Type::Poly(PolyType::FnType {
                    input: Box::new(Spanned::default()),
                    output: Box::new(self.return_type.clone().unwrap_or_default()),
                }))
            }
            None => Type::Poly(PolyType::FnType {
                input: Box::new(Spanned::default()),
                output: Box::new(self.return_type.clone().unwrap_or_default()),
            }),
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct StructDeclaration<'a> {
    pub identifier: Spanned<&'a str>,
    pub module: Option<&'a str>,
    pub generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
    pub fields: HashMap<Spanned<&'a str>, Spanned<Type<'a>>>,
}

impl<'a> StructDeclaration<'a> {
    pub fn canonical(&self) -> Identifier<'a> {
        Identifier::of(self.module, self.identifier.node)
    }
}

impl<'a> AsB2Type<'a> for StructDeclaration<'a> {
    fn as_b2_type(&self) -> Type<'a> {
        Type::Mono(MonoType::StructType(Spanned::new(
            self.identifier.span.clone(),
            self.canonical(),
        )))
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct TypeAlias<'a> {
    pub identifier: Spanned<&'a str>,
    pub module: Option<&'a str>,
    pub generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
    pub b2_type: Spanned<Type<'a>>,
}

impl<'a> TypeAlias<'a> {
    pub fn canonical(&self) -> Identifier<'a> {
        Identifier::of(self.module, self.identifier.node)
    }

    pub fn new(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        b2_type: Spanned<Type<'a>>,
    ) -> Self {
        Self {
            identifier,
            module: None,
            generics,
            b2_type,
        }
    }
}

impl<'a> AsB2Type<'a> for TypeAlias<'a> {
    fn as_b2_type(&self) -> Type<'a> {
        self.b2_type.node.clone()
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct EnumDeclaration<'a> {
    pub identifier: Spanned<&'a str>,
    pub module: Option<&'a str>,
    pub generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
    pub enumerations: Vec<(Spanned<&'a str>, Vec<Spanned<Type<'a>>>)>,
}

impl<'a> EnumDeclaration<'a> {
    pub fn canonical(&self) -> Identifier<'a> {
        Identifier::of(self.module, self.identifier.node)
    }

    pub fn new(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        enumerations: Vec<(Spanned<&'a str>, Vec<Spanned<Type<'a>>>)>,
    ) -> Self {
        Self {
            identifier,
            module: None,
            generics,
            enumerations,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct TraitDecl<'a> {
    pub identifier: Spanned<&'a str>,
    pub module: Option<&'a str>,
    pub generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
    pub prerequisites: Vec<Spanned<&'a str>>,
    pub decls: Vec<FunDeclComps<'a>>,
    pub impls: Vec<FunImplComps<'a>>,
}

impl<'a> TraitDecl<'a> {
    pub fn canonical(&self) -> Identifier<'a> {
        Identifier::of(self.module, self.identifier.node)
    }

    pub fn new(
        identifier: Spanned<&'a str>,
        generics: Vec<(Spanned<&'a str>, Vec<Spanned<&'a str>>)>,
        prerequisites: Vec<Spanned<&'a str>>,
        decls: Vec<FunDeclComps<'a>>,
        impls: Vec<FunImplComps<'a>>,
    ) -> Self {
        Self {
            identifier,
            module: None,
            generics,
            prerequisites,
            decls,
            impls,
        }
    }
}

use std::fmt::{Display, Formatter};

use crate::consts::pstms::MODULE_PATH_KW;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Identifier<'a> {
    pub module: Option<&'a str>,
    pub ident: &'a str,
}

impl<'a> Identifier<'a> {
    pub fn local(ident: &'a str) -> Self {
        Self {
            module: None,
            ident,
        }
    }

    pub fn in_module(module: &'a str, ident: &'a str) -> Self {
        Self {
            module: Some(module),
            ident,
        }
    }

    pub fn of(module: Option<&'a str>, ident: &'a str) -> Self {
        Self { module, ident }
    }

    pub fn within(self, module: Option<&'a str>) -> Self {
        match self.module {
            Some(_) => self,
            None => Self { module, ..self },
        }
    }
}

impl Display for Identifier<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self.module {
            Some(module) => write!(f, "{module}{MODULE_PATH_KW}{}", self.ident),
            None => write!(f, "{}", self.ident),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Path<'a>(&'a str);

impl<'a> Path<'a> {
    pub fn new(text: &'a str) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &'a str {
        self.0
    }

    pub fn is_qualified(&self) -> bool {
        self.0.contains(MODULE_PATH_KW)
    }

    pub fn segments(&self) -> impl Iterator<Item = &'a str> {
        self.0.split(MODULE_PATH_KW)
    }
}

impl Display for Path<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Reference<'a> {
    Written(Path<'a>),
    Resolved(Identifier<'a>),
}

impl<'a> Reference<'a> {
    pub fn written(text: &'a str) -> Self {
        Self::Written(Path::new(text))
    }

    pub fn identifier(&self) -> Identifier<'a> {
        match self {
            Self::Written(path) => Identifier::local(path.as_str()),
            Self::Resolved(id) => *id,
        }
    }

    pub fn text(&self) -> &'a str {
        match self {
            Self::Written(path) => path.as_str(),
            Self::Resolved(id) => id.ident,
        }
    }
}

impl Display for Reference<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Written(path) => write!(f, "{path}"),
            Self::Resolved(id) => write!(f, "{id}"),
        }
    }
}

impl<'a> From<Identifier<'a>> for Reference<'a> {
    fn from(id: Identifier<'a>) -> Self {
        Self::Resolved(id)
    }
}

impl<'a> From<&'a str> for crate::spanned::Spanned<Reference<'a>> {
    fn from(text: &'a str) -> Self {
        Self::empty(Reference::written(text))
    }
}

impl<'a> crate::spanned::Spanned<Reference<'a>> {
    pub fn identifier(&self) -> crate::spanned::Spanned<Identifier<'a>> {
        crate::spanned::Spanned::new(self.span.clone(), self.node.identifier())
    }

    pub fn bare(&self) -> crate::spanned::Spanned<&'a str> {
        crate::spanned::Spanned::new(self.span.clone(), self.node.text())
    }
}

impl<'a> crate::spanned::Spanned<Identifier<'a>> {
    pub fn bare(&self) -> crate::spanned::Spanned<&'a str> {
        crate::spanned::Spanned::new(self.span.clone(), self.node.ident)
    }
}

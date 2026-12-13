use std::{fmt::Display, ops::Deref};

#[derive(Debug, PartialEq, Clone, Hash, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Eq)]
pub struct Spanned<T> {
    pub span: Span,
    pub node: T,
}

impl<T: Default> Default for Spanned<T> {
    fn default() -> Self {
        Self {
            span: Span::default(),
            node: Default::default(),
        }
    }
}

impl<T> Spanned<T> {
    pub fn new(span: Span, node: T) -> Self {
        Self {
            span,
            node
        }
    }

    pub fn empty(node: T) -> Self {
        Self {
            span: Span::default(),
            node,
        }
    }
}

impl<T: PartialEq> PartialEq for Spanned<T> {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
    }
}

impl<T: std::hash::Hash> std::hash::Hash for Spanned<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.node.hash(state);
    }
}

impl<T> From<T> for Spanned<T> {
    fn from(value: T) -> Self {
        Self::empty(value)
    }
}

impl<T: std::fmt::Debug> Deref for Spanned<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.node
    }
}

impl<T: Display> Display for Spanned<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.node.fmt(f)
    }
}

#[derive(Debug)]
pub struct Documented<'a, T> {
    pub item: T,
    pub doc: &'a str,
}

impl<'a, T> Deref for Documented<'a, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.item
    }
}

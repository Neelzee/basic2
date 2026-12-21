use std::{collections::HashMap, marker::PhantomData};

pub type Key<'a> = (usize, &'a str);
#[derive(Debug, Clone)]
pub struct SymbolTable<'a, T, K = &'a str> {
    _pd: PhantomData<&'a K>,
    symbols: HashMap<usize, HashMap<K, T>>,
}

impl<'a, T, K: Eq + std::hash::Hash> SymbolTable<'a, T, K> {
    pub fn new() -> Self {
        Self {
            _pd: Default::default(),
            symbols: HashMap::new(),
        }
    }

    pub fn lookup_type(&self, (scope, ident): (usize, K)) -> Option<&T> {
        match scope {
            0 => self.symbols.get(&scope).and_then(|st| st.get(&ident)),
            _ => self
                .symbols
                .get(&scope)
                .and_then(|st| st.get(&ident))
                .or_else(|| self.lookup_type((scope - 1, ident))),
        }
    }

    pub fn insert_type(mut self, (scope, ident): (usize, K), value: T) -> Self {
        self.symbols.entry(scope).or_default().insert(ident, value);
        self
    }

    pub fn drop_scope(mut self, scope: usize) -> Self {
        self.symbols.remove(&scope);
        self
    }
}

impl<'a, T> SymbolTable<'a, T> {
    pub fn lookup(&self, (scope, ident): Key<'a>) -> Option<&T> {
        match scope {
            0 => self.symbols.get(&scope).and_then(|st| st.get(ident)),
            _ => self
                .symbols
                .get(&scope)
                .and_then(|st| st.get(ident))
                .or_else(|| self.lookup((scope - 1, ident))),
        }
    }

    pub fn insert(mut self, (scope, ident): Key<'a>, value: T) -> Self {
        self.symbols.entry(scope).or_default().insert(ident, value);
        self
    }

    pub fn replace(mut self, (scope, ident): Key<'a>, value: T) -> Self {
        let owner = (0..=scope)
            .rev()
            .find(|s| {
                self.symbols
                    .get(s)
                    .is_some_and(|table| table.contains_key(ident))
            })
            .unwrap_or(scope);
        self.symbols.entry(owner).or_default().insert(ident, value);
        self
    }
}

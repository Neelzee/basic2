use std::{collections::HashMap, marker::PhantomData};

pub type Key<'a> = (usize, &'a str);

pub fn visible_scopes(scope: usize, floor: usize, reach: usize) -> impl Iterator<Item = usize> {
    (floor.max(1)..=scope).rev().chain((1..=reach).rev())
}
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

impl<'a, T, K: Eq + std::hash::Hash + Copy> SymbolTable<'a, T, K> {
    pub fn lookup(&self, (scope, ident): (usize, K)) -> Option<&T> {
        self.lookup_type((scope, ident))
    }

    pub fn lookup_in(
        &self,
        scope: usize,
        floor: usize,
        reach: usize,
        ident: K,
        qualified: Option<K>,
    ) -> Option<&T> {
        visible_scopes(scope, floor, reach)
            .find_map(|s| self.symbols.get(&s).and_then(|st| st.get(&ident)))
            .or_else(|| qualified.and_then(|q| self.symbols.get(&0).and_then(|st| st.get(&q))))
            .or_else(|| self.symbols.get(&0).and_then(|st| st.get(&ident)))
    }

    pub fn any_visible(
        &self,
        scope: usize,
        floor: usize,
        reach: usize,
        at_root: impl Fn(&K) -> bool,
        wanted: impl Fn(&T) -> bool,
    ) -> bool {
        visible_scopes(scope, floor, reach)
            .filter_map(|s| self.symbols.get(&s))
            .any(|table| table.values().any(&wanted))
            || self.symbols.get(&0).is_some_and(|table| {
                table
                    .iter()
                    .any(|(key, value)| at_root(key) && wanted(value))
            })
    }

    pub fn lookup_exact(&self, ident: K) -> Option<&T> {
        self.symbols.get(&0).and_then(|st| st.get(&ident))
    }

    pub fn replace_in(
        mut self,
        scope: usize,
        floor: usize,
        reach: usize,
        ident: K,
        qualified: Option<K>,
        value: T,
    ) -> Self {
        let local = visible_scopes(scope, floor, reach).find(|s| {
            self.symbols
                .get(s)
                .is_some_and(|table| table.contains_key(&ident))
        });
        let at_root = |this: &Self, key: &K| {
            this.symbols
                .get(&0)
                .is_some_and(|table| table.contains_key(key))
        };
        let (owner, key) = match local {
            Some(s) => (s, ident),
            None => match qualified {
                Some(q) if at_root(&self, &q) => (0, q),
                _ if at_root(&self, &ident) => (0, ident),
                _ => (scope, ident),
            },
        };
        self.symbols.entry(owner).or_default().insert(key, value);
        self
    }

    pub fn insert(self, slot: (usize, K), value: T) -> Self {
        self.insert_type(slot, value)
    }

    pub fn replace(mut self, (scope, ident): (usize, K), value: T) -> Self {
        let owner = (0..=scope)
            .rev()
            .find(|s| {
                self.symbols
                    .get(s)
                    .is_some_and(|table| table.contains_key(&ident))
            })
            .unwrap_or(scope);
        self.symbols.entry(owner).or_default().insert(ident, value);
        self
    }
}

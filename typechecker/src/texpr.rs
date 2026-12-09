use std::collections::HashMap;

use crate::b2::typ::B2Type;
use common::spanned::Spanned;
use parser::common::primitive::Primitive;

enum TExpr<'a> {
    Literal(Spanned<Primitive<'a>>),
    Tuple {
        fst: Box<Spanned<Self>>,
        ft: B2Type<'a>,
        snd: Box<Spanned<Self>>,
        st: B2Type<'a>,
    },
    List {
        elems: Vec<Spanned<Self>>,
        r#type: B2Type<'a>,
    },
    Struct {
        kind: Spanned<&'a str>,
        fields: HashMap<Spanned<&'a str>, Spanned<Self>>,
    },
    FnCall {
        fun: Spanned<&'a str>,
        args: Vec<Spanned<TExpr<'a>>>,
    },
}

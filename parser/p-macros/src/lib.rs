/// Wraps a value in a `Spanned` with an empty span. Tests don't care about spans:
/// `Spanned`'s `PartialEq` only compares `node`.
#[macro_export]
macro_rules! sp {
    ($e:expr) => {
        ::common::spanned::Spanned::empty($e)
    };
}

/// `id!(foo)` is a spanned identifier: `Spanned<&str>` holding "foo".
#[macro_export]
macro_rules! id {
    ($i:ident) => {
        $crate::sp!(stringify!($i))
    };
}

#[macro_export]
macro_rules! b2 {
    (
        LET ($($v:ident),*) >< $var:ident;
    ) => {
        PStmt::new_tuple_unpack(vec![$($crate::id!($v)),*], $crate::sp!(PExpr::Variable(stringify!($var))))
    };
    (
        LET $ident:ident: $type:ident;
    ) => {
        PStmt::new_var_decl($crate::id!($ident), $crate::sp!(ltype!($type)))
    };
    (
        LET $ident:ident: $type:expr;
    ) => {
        PStmt::new_var_decl($crate::id!($ident), $type.into())
    };
    (
        ALIAS $ident:ident = $type:ident;
    ) => {
        PStmt::new_type_alias($crate::id!($ident), Vec::new(), $crate::sp!(ltype!($type)))
    };
    (
        ALIAS $ident:ident = $type:expr;
    ) => {
        PStmt::new_type_alias($crate::id!($ident), Vec::new(), $type.into())
    };
    (
        LET $ident:ident = $expr:expr;
    ) => {
        PStmt::new_var_decl_ass($crate::id!($ident), None, $crate::sp!($expr.into()))
    };
    (
        LET $ident:ident: $type:expr, $expr:expr;
    ) => {
        PStmt::new_var_decl_ass($crate::id!($ident), Some($type.into()), $crate::sp!($expr.into()))
    };
    (
        LET $ident:ident: $type:ident, $expr:expr;
    ) => {
        PStmt::new_var_decl_ass($crate::id!($ident), Some($crate::sp!(ltype!($type))), $crate::sp!($expr.into()))
    };
    (
        STRUCTURE $ident:ident WITH
            $( IMPL $field:ident = $expr:expr; )*
        END
    ) => {
        PExpr::Struct {
            ident: $crate::id!($ident),
            field_implementations: hashmap![$( ($crate::id!($field), $crate::sp!($expr.into())), )*]
        }
    };
    // DECL has an arm per (ident | expr) x (param | return) combination: an
    // already-parsed `$x:expr` can't be re-matched as an `ident` by `ltype!`/
    // `create_return_type!`, so each combination needs its own arm.
    (
        DECL $ident:ident( $( $i:ident ),* )$(: $ret:ident)?;
    ) => {
        PStmt::new_fn_decl($crate::id!($ident), vec![$( $crate::sp!(ltype!($i)) ),*], Vec::new(), create_return_type!($($ret)?))
    };
    (
        DECL $ident:ident( $($i:ident),* )$(: $ret:expr)?;
    ) => {
        PStmt::new_fn_decl($crate::id!($ident), vec![$( $crate::sp!(ltype!($i)) ),*], Vec::new(), create_return_type!($($ret)?))
    };
    (
        DECL $ident:ident( $( $i:expr ),* )$(: $ret:ident)?;
    ) => {
        PStmt::new_fn_decl($crate::id!($ident), vec![$( $i.into() ),*], Vec::new(), create_return_type!($($ret)?))
    };
    (
        DECL $ident:ident( $($i:expr),* )$(: $ret:expr)?;
    ) => {
        PStmt::new_fn_decl($crate::id!($ident), vec![$( $i.into() ),*], Vec::new(), create_return_type!($($ret)?))
    };
}

#[macro_export]
macro_rules! create_return_type {
    () => {
        None
    };
    ($ret:ident) => {
        Some($crate::sp!(ltype!($ret)))
    };
    ($ret:expr) => {
        Some($ret.into())
    };
}

#[macro_export]
macro_rules! lif {
    (
        $cond:expr,
        $( $body:expr );*
    ) => {
        PStmt::If {
            condition: $crate::sp!($cond.into()),
            body: vec![
                $( $body, )*
            ]
        }
    };
}

#[macro_export]
macro_rules! lv {
    (
        $ident:expr
    ) => {
        PExpr::Variable($ident)
    };
    (
        $ident:ident
    ) => {
        PExpr::Variable(stringify!($ident))
    };
}

#[macro_export]
macro_rules! lbop {
    (
        $l:expr,
        $op:expr,
        $r:expr
    ) => {
        PExpr::Op(Box::new(B2Op::binary($l.into(), $op, $r.into()).into()))
    };
}

#[macro_export]
macro_rules! lvdar {
    (
        $ident:expr,
        $type:expr,
        $value:expr
    ) => {
        VariableDeclarationAssignment {
            identifier: $ident.into(),
            variable_type: Some($type.into()),
            value: $crate::sp!($value.into()),
        }
    };
    (
        $ident:expr,
        $value:expr
    ) => {
        VariableDeclarationAssignment {
            identifier: $ident.into(),
            variable_type: None,
            value: $crate::sp!($value.into()),
        }
    };
}

#[macro_export]
macro_rules! lvda {
    (
        $ident:expr,
        $type:expr,
        $value:expr
    ) => {
        PStmt::new_var_decl_ass(
            $ident.into(),
            Some($type.into()),
            $crate::sp!($value.into()),
        )
    };
    (
        $ident:expr,
        $value:expr
    ) => {
        PStmt::new_var_decl_ass($ident.into(), None, $crate::sp!($value.into()))
    };
}

#[macro_export]
macro_rules! lvra {
    (
        $ident:expr,
        $value:expr
    ) => {
        PStmt::VariableReassignment {
            ident: $ident.into(),
            reassignment: None,
            new_value: $crate::sp!($value.into()),
        }
    };
}

#[macro_export]
macro_rules! lg {
    (
        $expr:expr
    ) => {
        PExpr::Group(Box::new($crate::sp!($expr.into())))
    };
}

#[macro_export]
macro_rules! lai {
    (
        $indexee:expr,
        $indexer:expr
    ) => {
        PExpr::Op(Box::new(
            B2Op::postfix($indexee.into(), Postfix::Index($indexer.into())).into(),
        ))
    };
}

#[macro_export]
macro_rules! lfne {
    (
        $ident:expr,
        $($expr:expr),*
    ) => {
        PExpr::FunctionCall {
            ident: $ident,
            arguments: vec![$($crate::sp!($expr.into())),*],
        }
    };
}

#[macro_export]
macro_rules! lfin {
    (
        $ident:expr,
        $($expr:expr),*
    ) => {
        PStmt::FunctionInvocation {
            ident: $ident,
            arguments: vec![$($crate::sp!($expr.into())),*],
        }
    };
}

#[macro_export]
macro_rules! lprt {
    (
        $($expr:expr),*
    ) => {
        lfin!($crate::sp!("PRINT"), $($expr),*)
    };
}

#[macro_export]
macro_rules! rt {
    () => {
        PStmt::Return { value: None }
    };
    (
        $expr:expr
    ) => {
        PStmt::Return {
            value: Some($crate::sp!($expr.into())),
        }
    };
}

#[macro_export]
macro_rules! leel {
    () => {
        PExpr::List(Vec::new())
    };
}

#[macro_export]
macro_rules! lfnt {
    (
        $input:expr,
        $output:expr
    ) => {
        Type::Poly(PolyType::FnType {
            input: Box::new($crate::sp!($input)),
            output: Box::new($crate::sp!($output)),
        })
    };
    (
        $input:expr,
        $($rem:expr),*
    ) => {
        Type::Poly(PolyType::FnType {
            input: Box::new($crate::sp!($input)),
            output: Box::new($crate::sp!(lfnt!($($rem),*))),
        })
    };
}

/// One type component: a keyword (`INT`) or an arbitrary `Type` expression.
#[macro_export]
macro_rules! ltarg {
    ($i:ident) => {
        $crate::ltype!($i)
    };
    ($e:expr) => {
        $e
    };
}

#[macro_export]
macro_rules! ltype {
    ( IT ) => { Type::Mono(MonoType::SelfType) };
    ( NIL ) => { Type::Mono(MonoType::Nil) };
    ( STR ) => { Type::Mono(MonoType::Str) };
    ( INT ) => { Type::Mono(MonoType::Int) };
    ( FLOAT ) => { Type::Mono(MonoType::Float) };
    ( BOOL ) => { Type::Mono(MonoType::Bool) };
    (
        $id:expr ; $va:expr
    ) => {
        Type::Mono(MonoType::EnumVariant($id.into(), $va.into()))
    };
    (
        [ $($i:tt)+ ]
    ) => {
        Type::Poly(PolyType::List(Box::new($crate::sp!($crate::ltarg!($($i)+)))))
    };
    // First component is split into ident / expr arms (an `expr` fragment can't
    // be re-matched as a keyword); the rest is forwarded as raw tokens.
    (
        ( $f:ident, $($s:tt)+ )
    ) => {
        Type::Poly(PolyType::Tuple {
            fst: Box::new($crate::sp!(ltype!($f))),
            snd: Box::new($crate::sp!($crate::ltarg!($($s)+))),
        })
    };
    (
        ( $f:expr, $($s:tt)+ )
    ) => {
        Type::Poly(PolyType::Tuple {
            fst: Box::new($crate::sp!($f)),
            snd: Box::new($crate::sp!($crate::ltarg!($($s)+))),
        })
    };
    // `A => B => C` is right-nested: A => (B => C)
    (
        $i:ident => $($o:ident)=>+
    ) => {
        Type::Poly(PolyType::FnType {
            input: Box::new($crate::sp!(ltype!($i))),
            output: Box::new($crate::sp!(ltype!($($o)=>+))),
        })
    };
}

#[macro_export]
macro_rules! lyv {
    ($t:expr) => {
        Type::Mono(MonoType::TypeVar($t.into()))
    };
}

#[macro_export]
macro_rules! hashmap {
    () => {
        ::std::collections::HashMap::new()
    };
    (
        $(($key:expr, $val:expr)),+ $(,)?
    ) => {
        ::std::collections::HashMap::from([$(($key, $val)),+])
    };
}

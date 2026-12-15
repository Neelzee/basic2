use crate::interpreter::{gst::GlobalSymbolTable, gstate::IE};
use common::{
    spanned::Spanned,
    types::{MonoType, Type},
};
use parser::{pexpr::PExpr, pstmt::decls::variants::FunctionDeclaration};

pub const PRINT_IDENT: &'static str = "PRINT";

pub fn add_stdlib(mut gst: GlobalSymbolTable) -> GlobalSymbolTable {
    gst = gst.insert_fn_decl(
        PRINT_IDENT,
        FunctionDeclaration {
            identifier: PRINT_IDENT.into(),
            parameters: vec![
                Type::Mono(MonoType::TypeVarGen("T".into(), vec!["SHOWABLE".into()])).into(),
            ],
            generics: Vec::new(),
            return_type: None,
        },
    );
    gst
}

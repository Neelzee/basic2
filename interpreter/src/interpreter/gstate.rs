use crate::interpreter::{gst::GlobalSymbolTable, nil};
use common::{ToB2, spanned::Spanned, types::Type};
use parser::{pexpr::PExpr, pstmt::when_match::WhenMatch, utils::convert_error};

#[derive(Debug, Clone)]
pub enum IE<'a> {
    StackOverflow {
        function: Spanned<&'a str>,
        call_depth: usize,
    },
    Import {
        module: Spanned<&'a str>,
        error: Box<Self>,
    },
    ImportMissingItem {
        module: Spanned<&'a str>,
        kind: String,
        name: Spanned<&'a str>,
    },
    ImportUnreachable {
        module: Spanned<&'a str>,
    },
    ExportMissingItem {
        kind: String,
        name: Spanned<&'a str>,
    },
    ExportOutsideModule(Spanned<&'a str>),
    IOError {
        path: String,
        error: String,
    },
    ParseError {
        module: String,
        error: String,
    },
    EnumTypeMissmatch {
        r#enum: Spanned<&'a str>,
        expected_type: Spanned<Type<'a>>,
        inferred_type: Spanned<Type<'a>>,
    },
    Overflow {
        lhs: i32,
        rhs: i32,
    },
    ModuloOnZero,
    DivOnZero,
    WhenErrorExpectedTypeGotList {
        r#match: WhenMatch<'a>,
        list: Vec<Spanned<PExpr<'a>>>,
        r#type: Type<'a>,
    },
    WhenErrorExpectedStructGotList {
        r#match: WhenMatch<'a>,
        list: Vec<Spanned<PExpr<'a>>>,
    },
    ExpectedBoolGot(Spanned<PExpr<'a>>),
    UnpackingNonUnpackableType(Type<'a>),
    UnpackingNonUnpackableValue(Spanned<PExpr<'a>>),
    IndexingErrorOutOfBounds {
        index: isize,
        bounds: usize,
    },
    IndexingErrorInvalidIndexee {
        indexee: Spanned<PExpr<'a>>,
    },
    IndexingErrorInvalidType {
        index: Spanned<PExpr<'a>>,
        indexee: Spanned<PExpr<'a>>,
    },
    UnpackingCountMissmatch {
        ident_count: usize,
        expr_count: usize,
    },
    MissingPrerequisite {
        r#type: Spanned<Type<'a>>,
        skill: Spanned<&'a str>,
        prerequisite: Spanned<&'a str>,
    },
    InstinctPayloadMissingSkill {
        r#enum: Spanned<&'a str>,
        payload: Spanned<Type<'a>>,
        skill: Spanned<&'a str>,
        method: Spanned<&'a str>,
    },
    WhenGuardNotBool,
    FnErrMissingArgument(Spanned<&'a str>, usize, Spanned<&'a str>),
    UndefinedVariable(Spanned<&'a str>),
    FnErrMissingImplementation(Spanned<&'a str>),
    UnknownNativeFunction(Spanned<&'a str>),
    UnknownEnum(Spanned<&'a str>),
    UnknownStruct(Spanned<&'a str>),
    UnknownType(Spanned<&'a str>),
    GenericShadowsType(Spanned<&'a str>),
    ArgumentTypeMismatch {
        function: Spanned<&'a str>,
        expected_type: Type<'a>,
        actual: Spanned<Type<'a>>,
    },
    VariableTypeMismatch {
        variable: Spanned<&'a str>,
        expected_type: Type<'a>,
        actual: Spanned<Type<'a>>,
    },
    GenericBoundNotMet {
        owner: Spanned<&'a str>,
        generic: Spanned<&'a str>,
        skill: Spanned<&'a str>,
        actual: Spanned<Type<'a>>,
    },
    GenericConflict {
        owner: Spanned<&'a str>,
        generic: Spanned<&'a str>,
        bound_to: Type<'a>,
        actual: Spanned<Type<'a>>,
    },
    UnknownEnumVariant {
        r#enum: Spanned<&'a str>,
        variant: Spanned<&'a str>,
    },
    EnumVariantArity {
        r#enum: Spanned<&'a str>,
        variant: Spanned<&'a str>,
        expected: usize,
        got: usize,
    },
    FnErrMissingDeclaration(Spanned<&'a str>),
    FnErrArgumentMissMatch(Spanned<&'a str>, usize, usize),
    FnErrArgumentParity {
        expected: usize,
        got: usize,
    },
    StructAccessingOnNonStruct(Spanned<&'a str>, Spanned<&'a str>, Type<'a>),
    StructAccessingOnNonExistingField {
        ident: Spanned<&'a str>,
        field: Spanned<&'a str>,
    },
    StructAccessingOnNonExistingStruct {
        ident: Spanned<&'a str>,
        field: Spanned<&'a str>,
    },
    TraitErrMissingDeclaration {
        r#type: Spanned<Type<'a>>,
        skill: Spanned<&'a str>,
    },
    NoNativeImplementation {
        r#type: Spanned<Type<'a>>,
        skill: Spanned<&'a str>,
        method: Spanned<&'a str>,
    },
    TraitErrMissingMethod {
        r#type: Spanned<Type<'a>>,
        skill: Spanned<&'a str>,
        method: Spanned<&'a str>,
    },
    TraitErrUnknownMethod {
        skill: Spanned<&'a str>,
        method: Spanned<&'a str>,
    },
    TraitErrUnknownSkill(Spanned<&'a str>),
    ByInstinctOutsideImpl,
    MoreArgumentsSuppliedToFunctionThanExpected(
        Spanned<&'a str>,
        Vec<Spanned<PExpr<'a>>>,
        Vec<(Spanned<&'a str>, Option<Spanned<PExpr<'a>>>)>,
    ),
    // NOTE: Needed?
    MissingVariableDeclaration(Spanned<&'a str>),
    BreakOutsideLoop,
    ContinueOutsideLoop,
    OperandTypeMismatch {
        expected: &'static str,
        got: Vec<Spanned<PExpr<'a>>>,
    },
}

impl IE<'_> {
    pub fn location(&self) -> (usize, usize) {
        match self {
            Self::WhenErrorExpectedTypeGotList { list, .. } => list
                .first()
                .map(|x| (x.span.start, x.span.end))
                .unwrap_or_default(),
            Self::WhenErrorExpectedStructGotList { list, .. } => list
                .first()
                .map(|x| (x.span.start, x.span.end))
                .unwrap_or_default(),
            Self::UnpackingNonUnpackableType(_)
            | Self::UnpackingCountMissmatch { .. }
            | Self::WhenGuardNotBool
            | Self::InstinctPayloadMissingSkill { .. }
            | Self::MissingPrerequisite { .. }
            | Self::IndexingErrorOutOfBounds { .. } => (0, 0),
            Self::IndexingErrorInvalidIndexee { indexee } => (indexee.span.start, indexee.span.end),
            Self::FnErrMissingArgument(s, _, e) => (s.span.start, e.span.end),
            Self::IndexingErrorInvalidType {
                index: s,
                indexee: e,
            } => (s.span.start, e.span.end),
            Self::ExpectedBoolGot(spanned) => (spanned.span.start, spanned.span.end),
            Self::FnErrMissingImplementation(spanned)
            | Self::UnknownNativeFunction(spanned)
            | Self::UnknownEnum(spanned)
            | Self::UnknownStruct(spanned)
            | Self::UnknownType(spanned)
            | Self::GenericShadowsType(spanned)
            | Self::FnErrMissingDeclaration(spanned)
            | Self::UndefinedVariable(spanned) => (spanned.span.start, spanned.span.end),
            Self::UnknownEnumVariant { r#enum, variant }
            | Self::EnumVariantArity {
                r#enum, variant, ..
            } => (r#enum.span.start, variant.span.end),
            Self::FnErrArgumentMissMatch(spanned, _, _) => (spanned.span.start, spanned.span.end),
            Self::FnErrArgumentParity { .. } => (0, 0),
            Self::StructAccessingOnNonStruct(s, e, _) => (s.span.start, e.span.end),
            Self::StructAccessingOnNonExistingStruct { ident: s, field: e }
            | Self::StructAccessingOnNonExistingField { ident: s, field: e } => {
                (s.span.start, e.span.end)
            }
            Self::TraitErrMissingDeclaration { r#type, .. } => (r#type.span.start, r#type.span.end),
            Self::NoNativeImplementation { method, .. }
            | Self::TraitErrMissingMethod { method, .. }
            | Self::TraitErrUnknownMethod { method, .. } => (method.span.start, method.span.end),
            Self::TraitErrUnknownSkill(spanned)
            | Self::MissingVariableDeclaration(spanned)
            | Self::MoreArgumentsSuppliedToFunctionThanExpected(spanned, _, _) => {
                (spanned.span.start, spanned.span.end)
            }
            Self::BreakOutsideLoop
            | Self::ContinueOutsideLoop
            | Self::ByInstinctOutsideImpl
            | Self::Overflow { .. }
            | Self::ModuloOnZero
            | Self::IOError { .. }
            | Self::ParseError { .. }
            | Self::DivOnZero => (0, 0),
            Self::OperandTypeMismatch { got, .. } => match (got.first(), got.last()) {
                (Some(f), Some(l)) => (f.span.start, l.span.end),
                _ => (0, 0),
            },
            Self::Import { module, .. } => (module.span.start, module.span.end),
            Self::ImportMissingItem { name, .. } => (name.span.start, name.span.end),
            Self::ImportUnreachable { module } => (module.span.start, module.span.end),
            Self::ExportMissingItem { name, .. } => (name.span.start, name.span.end),
            Self::ExportOutsideModule(name) => (name.span.start, name.span.end),
            Self::EnumTypeMissmatch {
                inferred_type: actual,
                ..
            }
            | Self::GenericBoundNotMet { actual, .. }
            | Self::ArgumentTypeMismatch { actual, .. }
            | Self::VariableTypeMismatch { actual, .. }
            | Self::GenericConflict { actual, .. } => (actual.span.start, actual.span.end),
            Self::StackOverflow {
                function: Spanned { span, .. },
                ..
            } => (span.start, span.end),
            Self::UnpackingNonUnpackableValue(Spanned { span, .. }) => (span.start, span.end),
        }
    }

    pub fn convert_error(&self) -> String {
        match self {
            IE::WhenErrorExpectedTypeGotList { list, r#type, .. } => format!(
                "Expected type: {}, got list: [{}]",
                r#type.to_b2(),
                list.into_iter()
                    .map(|x| x.to_b2())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            IE::WhenErrorExpectedStructGotList { list, .. } => format!(
                "Expected struct, got list: [{}]",
                list.into_iter()
                    .map(|x| x.to_b2())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            IE::ExpectedBoolGot(spanned) => format!("Expected BOOL, got {}", spanned.to_b2()),
            IE::UnpackingNonUnpackableType(t) => format!("Cannot unpack type: {}", t.to_b2()),
            IE::IndexingErrorOutOfBounds { index, bounds } => {
                format!("Index: {index} out of bounds: {bounds}")
            }
            IE::IndexingErrorInvalidIndexee { indexee } => {
                format!("{} cannot be indexee", indexee.to_b2())
            }
            IE::IndexingErrorInvalidType { index, indexee } => format!(
                "{} (at {}, {}) cannot be inxed by {} (at {}, {})",
                index.to_b2(),
                index.span.start,
                index.span.end,
                indexee.to_b2(),
                indexee.span.start,
                indexee.span.end
            ),
            IE::UnpackingCountMissmatch {
                ident_count,
                expr_count,
            } => format!(
                "Unpacking count missmatch: identifiers: {}, expressions: {}",
                ident_count, expr_count
            ),
            IE::InstinctPayloadMissingSkill {
                r#enum,
                payload,
                skill,
                method,
            } => format!(
                "{} cannot be implemented BY INSTINCT for {}: its payload type {} does not implement {} of SKILL {}",
                method.node,
                r#enum.node,
                payload.node.to_b2(),
                method.node,
                skill.node
            ),
            IE::MissingPrerequisite {
                r#type,
                skill,
                prerequisite,
            } => format!(
                "TYPE {} cannot learn SKILL {}: it does not know its prerequisite SKILL {}",
                r#type.to_b2(),
                skill.node,
                prerequisite.node
            ),
            IE::WhenGuardNotBool => "The condition of a WHEN branch must be a BOOL".to_string(),
            IE::UndefinedVariable(ident) => format!(
                "Unknown variable {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::FnErrMissingImplementation(ident) => format!(
                "No function implementation for function: {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::UnknownStruct(ident) => format!(
                "No STRUCTURE called {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::UnknownEnum(ident) => format!(
                "No ENUMS called {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::ArgumentTypeMismatch {
                function,
                expected_type,
                actual,
            } => format!(
                "{} expects {}, got {} (at {}, {})",
                function.node,
                expected_type.to_b2(),
                actual.node.to_b2(),
                actual.span.start,
                actual.span.end
            ),
            IE::VariableTypeMismatch {
                variable,
                expected_type,
                actual,
            } => format!(
                "{} is declared as {}, but got {} (at {}, {})",
                variable.node,
                expected_type.to_b2(),
                actual.node.to_b2(),
                actual.span.start,
                actual.span.end
            ),
            IE::GenericBoundNotMet {
                owner,
                generic,
                skill,
                actual,
            } => format!(
                "{}: {} must know SKILL {}, but TYPE {} does not (at {}, {})",
                owner.node,
                generic.node,
                skill.node,
                actual.node.to_b2(),
                actual.span.start,
                actual.span.end
            ),
            IE::GenericConflict {
                owner,
                generic,
                bound_to,
                actual,
            } => format!(
                "{}: {} is already {}, but got {} (at {}, {})",
                owner.node,
                generic.node,
                bound_to.to_b2(),
                actual.node.to_b2(),
                actual.span.start,
                actual.span.end
            ),
            IE::UnknownType(ident) => format!(
                "No TYPE called {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::GenericShadowsType(ident) => format!(
                "The generic {} has the same name as a declared TYPE (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::UnknownEnumVariant { r#enum, variant } => format!(
                "ENUMS {} has no variant {} (at {}, {})",
                r#enum.node, variant.node, variant.span.start, variant.span.end
            ),
            IE::EnumVariantArity {
                r#enum,
                variant,
                expected,
                got,
            } => format!(
                "Variant {}.{} takes {} values, got {}",
                r#enum.node, variant.node, expected, got
            ),
            IE::UnknownNativeFunction(ident) => format!(
                "No native function called {} (at {}, {}) (how did you get this error?)",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::FnErrMissingDeclaration(ident) => format!(
                "No function declaration for function: {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::FnErrArgumentParity { expected, got } => {
                format!("Function arity error, expected {expected}, got {got}")
            }
            IE::StructAccessingOnNonStruct(_, _, kind) => {
                format!("TYPE {} is not a STRUCTURE", kind.to_b2())
            }
            IE::StructAccessingOnNonExistingField { ident, field } => format!(
                "STRUCTURE {} does not have field {}",
                ident.node, field.node
            ),
            IE::StructAccessingOnNonExistingStruct { ident, field } => format!(
                "STRUCTURE {} does not exist, on field access at {}, {}",
                ident.node, field.span.start, field.span.end
            ),
            IE::TraitErrMissingDeclaration { r#type, skill } => {
                format!("TYPE {} does not know SKILL {}", r#type.to_b2(), skill.node)
            }
            IE::NoNativeImplementation {
                r#type,
                skill,
                method,
            } => format!(
                "There is no native implementation of {} of SKILL {} for TYPE {}",
                method.node,
                skill.node,
                r#type.to_b2()
            ),
            IE::TraitErrMissingMethod {
                r#type,
                skill,
                method,
            } => format!(
                "TYPE {} knows SKILL {}, but does not implement {}",
                r#type.to_b2(),
                skill.node,
                method.node
            ),
            IE::TraitErrUnknownMethod { skill, method } => {
                format!("SKILL {} has no method called {}", skill.node, method.node)
            }
            IE::TraitErrUnknownSkill(skill) => format!("There is no SKILL called {}", skill.node),
            IE::ByInstinctOutsideImpl => {
                "BY INSTINCT is only allowed as the body of an IMPL".to_string()
            }
            IE::MoreArgumentsSuppliedToFunctionThanExpected(
                ident,
                arguments,
                expected_arguments,
            ) => format!(
                "Function ({}, (at {}, {})), expected {} arguments, (defined as: {}), but got {} arguments (defined as: {})",
                ident.node,
                ident.span.start,
                ident.span.end,
                expected_arguments.len(),
                expected_arguments
                    .into_iter()
                    .map(|x| -> String {
                        match x {
                            (s, None) => s.node.to_string(),
                            (s, Some(b)) => format!("{} = {}", s.node, b.to_b2()),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                arguments.len(),
                arguments
                    .into_iter()
                    .map(|x| x.to_b2())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            IE::MissingVariableDeclaration(ident) => format!(
                "Missing variable declaration: {} (at {}, {})",
                ident.node, ident.span.start, ident.span.end
            ),
            IE::BreakOutsideLoop => format!("Cannot BREAK outside loop"),
            IE::ContinueOutsideLoop => format!("Cannot CONTINUE outside loop"),
            IE::OperandTypeMismatch { expected, got } => format!(
                "Expected operands of type {expected}, got: [{}]",
                got.iter().map(|x| x.to_b2()).collect::<Vec<_>>().join(", ")
            ),
            IE::FnErrMissingArgument(_, _, _) | IE::FnErrArgumentMissMatch(_, _, _) => {
                format!("{self:?}")
            }
            IE::Overflow { lhs, rhs } => format!("Overflow on {lhs} and {rhs}"),
            IE::ModuloOnZero => format!("Modulo on zero"),
            IE::DivOnZero => format!("Division on zero"),
            IE::EnumTypeMissmatch {
                r#enum,
                expected_type: actual_type,
                inferred_type,
            } => {
                format!(
                    "Enum {} expected type: {} but got type {}",
                    r#enum.node,
                    actual_type.to_b2(),
                    inferred_type.to_b2()
                )
            }
            Self::ParseError { module, error } => {
                format!("Module: {} gave error:\n{}", module, error)
            }
            Self::IOError { path, error } => format!("Got IO error from: {}: {}", path, error),
            Self::ImportMissingItem { module, kind, name } => {
                format!("Module {} has no {} named {}", module, kind, name)
            }
            Self::ImportUnreachable { module } => {
                format!("Module {} cannot be reached from here", module)
            }
            Self::ExportMissingItem { kind, name } => {
                format!(
                    "Cannot export {} {}: it is not declared in this module",
                    kind, name
                )
            }
            Self::ExportOutsideModule(_) => {
                "EXPORT is only allowed at the top level of a module".to_string()
            }
            Self::Import { module, error } => format!(
                "Got error from module {}, while intepreting it: {}",
                module,
                error.convert_error()
            ),
            Self::StackOverflow {
                function: Spanned { node, .. },
                call_depth,
            } => format!("Stack Oveflow reached: {call_depth} in function {}", node),
            Self::UnpackingNonUnpackableValue(Spanned { node, .. }) => format!(
                "Unpacking on a value that can't be unpacked: {}",
                node.to_b2()
            ),
        }
    }
}

pub enum IR<'a, T> {
    Ok { gst: GlobalSymbolTable<'a>, val: T },
    Err(IE<'a>),
}

#[derive(Debug, Clone)]
pub enum Completion<'a> {
    Normal(Spanned<PExpr<'a>>),
    Break,
    Continue,
    Return(Spanned<PExpr<'a>>),
}

impl<'a> Completion<'a> {
    pub fn is_normal(&self) -> bool {
        match self {
            Completion::Normal(_) => true,
            _ => false,
        }
    }

    pub fn inner_or_nil(self) -> Spanned<PExpr<'a>> {
        match self {
            Completion::Normal(spanned) | Completion::Return(spanned) => spanned,
            _ => Spanned::empty(PExpr::Nil),
        }
    }
}

impl<'a, T> IR<'a, T> {
    pub fn map<F, K>(self, f: F) -> IR<'a, K>
    where
        F: Fn(T) -> K,
    {
        match self {
            Self::Ok { gst, val } => IR::Ok { val: f(val), gst },
            Self::Err(err) => IR::Err(err),
        }
    }

    pub fn scope<F, K>(self, f: F) -> IR<'a, K>
    where
        F: FnOnce((GlobalSymbolTable<'a>, T)) -> IR<'a, K>,
    {
        match self {
            IR::Ok { gst, val } => f((gst.scope(), val)).reduce_scope(),
            IR::Err(ie) => IR::Err(ie),
        }
    }

    pub fn and_then<F, K>(self, f: F) -> IR<'a, K>
    where
        F: FnOnce((GlobalSymbolTable<'a>, T)) -> IR<'a, K>,
    {
        match self {
            Self::Ok { gst, val } => f((gst, val)),
            Self::Err(err) => IR::Err(err),
        }
    }

    fn reduce_scope(self) -> Self {
        match self {
            Self::Ok { gst, val } => Self::Ok {
                gst: gst.drop_scope(),
                val,
            },
            err @ Self::Err(_) => err,
        }
    }

    pub fn unwrap_or(self, fallback: T) -> T {
        match self {
            IR::Ok { val, .. } => val,
            IR::Err(_) => fallback,
        }
    }
}

impl<'a, T> From<Result<IR<'a, T>, IE<'a>>> for IR<'a, T> {
    fn from(value: Result<IR<'a, T>, IE<'a>>) -> Self {
        match value {
            Ok(val) => val,
            Err(err) => Self::Err(err),
        }
    }
}

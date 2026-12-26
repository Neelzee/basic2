pub mod fns;
pub mod skill;
pub mod structs;
pub mod when;

pub const VARIABLE_DECLARATION_KW: &'static str = "LET";
pub const VARIABLE_TYPE_START_KW: &'static str = ":";

pub const BEGIN_MODULE_KW: &'static str = "BEGIN";
pub const MODULE_KW: &'static str = "MODULE";
pub const END_MODULE_KW: &'static str = "END";
pub const ONE_SPACE_KW: &'static str = " ";

pub const IF_STATEMENT_START_KW: &'static str = "IF";
pub const IF_STATEMENT_BODY_START_KW: &'static str = "THEN";
pub const IF_STATEMENT_END_KW: &'static str = "FI";

pub const WHILE_STATEMENT_START_KW: &'static str = "WHILE";
pub const WHILE_STATEMENT_BODY_START_KW: &'static str = "DO";
pub const WHILE_STATEMENT_END_KW: &'static str = "END";

pub const BLOCK_STATEMENT_START_KW: &'static str = "DO";
pub const BLOCK_STATEMENT_END_KW: &'static str = "END";

pub const SINGLE_LINE_COMMENT_KW: &'static str = "#";
pub const SINGLE_LINE_COMMENT_END_KW: &'static str = "\n";

pub const VARIABLE_REASIGNMENT_KW: &'static str = "=";
pub const END_STMT_KW: &'static str = ";";
pub const BREAK_STMT_KW: &'static str = "BREAK";
pub const CONTINUE_STMT_KW: &'static str = "CONTINUE";
pub const RETURN_STMT_KW: &'static str = "RETURN";

pub const ASSIGNMENT_KW: &'static str = "=";

pub const TYPE_ALIAS_KW: &'static str = "ALIAS";

pub const IMPORT_MODULE_KW: &'static str = "IMPORT";
pub const IMPORT_MODULE_SND_KW: &'static str = "MODULE";
pub const IMPORT_GREEDY_KW: &'static str = "GREEDILY";
pub const IMPORT_RENAME_KW: &'static str = "REBRAND";
pub const IMPORT_RENAME_SND_KW: &'static str = "AS";
pub const IMPORT_PARENT_KW: &'static str = "PARENT";

pub const MODULE_PATH_KW: &'static str = "<-";

pub const IMPORT_BLOCK_START_KW: &'static str = "WITH";
pub const IMPORT_BLOCK_END_KW: &'static str = "END";
pub const IMPORT_TAKE_KW: &'static str = "TAKE";
pub const IMPORT_DISGUISE_KW: &'static str = "DISGUISE";
pub const IMPORT_DISGUISE_TO_KW: &'static str = "TO";
pub const EXPORT_KW: &'static str = "EXPORT";
pub const EXPORT_GIVE_KW: &'static str = "GIVE";
pub const IMPORT_KIND_VARIABLE_KW: &'static str = "VARIABLE";
pub const IMPORT_KIND_FUNCTION_KW: &'static str = "FUNCTION";
pub const IMPORT_KIND_TYPE_KW: &'static str = "TYPE";
pub const IMPORT_KIND_SKILL_KW: &'static str = "SKILL";
pub const IMPORT_KIND_MODULE_KW: &'static str = "MODULE";

pub const MULTI_LINE_COMMENT_START_KW: &'static str = "-#";
pub const MULTI_LINE_COMMENT_END_KW: &'static str = "#-";

pub const FOR_START_KW: &'static str = "FOR";
pub const FOR_CONDITION_START_KW: &'static str = "(";
pub const FOR_CONDITION_END_KW: &'static str = ")";
pub const FOR_BODY_START_KW: &'static str = "THEN";
pub const FOR_END_KW: &'static str = "END";

pub const ENUM_START_KW: &'static str = "ENUMS";
pub const ENUM_END_KW: &'static str = "END";
pub const ENUM_INDEXING_KW: &'static str = ".";

pub const UNUSED_IDENTIFIER_KW: &'static str = "_";
pub const UNUSED_IDENTIFIER_CHAR: char = '_';

pub const NATIVE_IMPL_KW: &'static str = "BY INSTINCT";

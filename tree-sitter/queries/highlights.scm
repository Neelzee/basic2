(ident) @variable

(comment) @comment
(multi_line_comment) @comment

(int) @number
(float) @number.float
(bool) @boolean
(string) @string
(nil) @constant.builtin

[
  "BEGIN" "MODULE" "END" "LET" "IMPORT" "ALIAS" "IF" "THEN" "FI" "WHILE" "DO" "FOR"
  "WHEN" "IS" "FOLLOWS" "BREAK" "CONTINUE" "RETURN" "DECL" "IMPL" "DOES"
  "INVOKE" "STRUCTURE" "WHERE" "WITH" "SKILL" "KNOWS" "ENUMS" 
  "BY" "INSTINCT" "NATIVE" "GREEDILY" "REBRAND" "AS" "TAKE" "GIVE" "EXPORT" "DISGUISE" "TO" "ON"
] @keyword

[
  "+" "-" "*" "/" "^" "!" "OR" "AND" "==" "!=" "<" ">" "<=" ">=" "=" "<-"
  "+=" "-=" "*=" "/=" "><" "++" "--" "=>" "..." "::" "MODULO"
] @operator

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["," ";" ":" "."] @punctuation.delimiter

(type ["INT" "FLOAT" "BOOL" "STR" "NIL" "IT"] @type.builtin)
(enum_type enum: (ident) @type)
(type_alias name: (ident) @type)
(struct_decl struct: (ident) @type)
(generic_param name: (ident) @type)
(struct struct: (ident) @type)

(skill_stmt name: (ident) @type.interface)
(skill_stmt prerequisite: (ident) @type.interface)
(skill_impl_stmt skill: (ident) @type.interface)
(generic_param skill: (ident) @type.interface)

(import_total module: (ident) @module)
(import_total rename: (ident) @module)
(import_partial module: (ident) @module)
(import_greedy module: (ident) @module)
(import_take name: (ident) @variable)
(import_disguise name: (ident) @variable)
(import_disguise rename: (ident) @variable)
(export_give name: (ident) @variable)
(import_kind) @type.builtin

(fn_decl function: (ident) @function)
(fn_impl function: (ident) @function)
(fn_call function: (ident) @function.call)
(param name: (ident) @variable.parameter)
(struct_decl field: (ident) @property)
(struct field: (ident) @property)
(struct_index (ident) @property .)
(enum_decl_stmt enum_instance: (ident) @constant)
(enum (ident) @type . (ident) @constant)
(var_decl name: (ident) @variable)
(source_file module_name: (ident) @module)

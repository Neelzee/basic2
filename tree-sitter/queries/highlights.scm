; Neovim: last match wins, so the generic fallback goes first.
(ident) @variable

(comment) @comment
(multi_line_comment) @comment

(int) @number
(float) @number.float
(bool) @boolean
(string) @string
(nil) @constant.builtin

[
  "BEGIN" "MODULE" "END" "LET" "USE" "ALIAS" "IF" "THEN" "FI" "WHILE" "DO" "FOR"
  "WHEN" "IS" "FOLLOWS" "BREAK" "CONTINUE" "RETURN" "DECL" "IMPL" "DOES"
  "INVOKE" "STRUCTURE" "WHERE" "WITH" "SKILL" "KNOWS" "ENUMS"
] @keyword

[
  "+" "-" "*" "/" "%" "^" "!" "&&" "||" "AND" "==" "!=" "<" ">" "<=" ">=" "="
  "+=" "-=" "*=" "/=" "><" "++" "--" "=>" "..." "::"
] @operator

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["," ";" ":" "."] @punctuation.delimiter

(type ["INT" "FLOAT" "BOOL" "STR" "NIL" "IT"] @type.builtin)
(enum_type enum: (ident) @type)
(type_alias name: (ident) @type)
(struct_decl struct: (ident) @type)
(generic_param name: (ident) @type)
(struct struct: (ident) @type)

; skills are interface-like types
(skill_stmt name: (ident) @type.interface)
(skill_stmt restriction: (ident) @type.interface)
(skill_impl_stmt skill: (ident) @type.interface)
(generic_param skill: (ident) @type.interface)

(use_stmt module: (ident) @module)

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

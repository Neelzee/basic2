/**
 * @file Basic2: Electric Boogaloo
 * @author Neelzee <nilsien2001@gmail.com>
 * @license MIT
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

import * as KW from "./keywords.js";

const sep1 = (/** @type {RuleOrLiteral} */ rule, /** @type {RuleOrLiteral} */ sep) => seq(rule, repeat(seq(sep, rule)));
const sep0 = (/** @type {RuleOrLiteral} */ rule, /** @type {RuleOrLiteral} */ sep) => optional(sep1(rule, sep));

export default grammar({
  name: "basic2",

  extras: $ => [/\s/, $.comment, $.multi_line_comment],

  word: $ => $.ident,

  conflicts: $ => [[$.enum, $.enum_type], [$._expr, $.enum_type], [$.struct_decl, $._name], [$.nil, $.type]],

  rules: {
    source_file: $ => choice(
      seq(
        KW.BEGIN_MODULE_KW, KW.MODULE_KW, field("module_name", $.ident),
        repeat($._statement),
        KW.MODULE_KW, field("module_name", $.ident), KW.END_MODULE_KW,
      ),
      repeat($._statement),
    ),

    _statement: $ => choice(
      $.var_decl,
      $.var_decl_reass,
      $.struct_reass,
      $.invoke_fn,
      $.block_stmt,
      $.for_stmt,
      $.fn_decl,
      $.fn_impl,
      $.if_stmt,
      $.while_stmt,
      $.when_stmt,
      $.enum_decl_stmt,
      $.struct_decl,
      $.type_alias,
      $.skill_stmt,
      $.skill_impl_stmt,
      $.import_total,
      $.import_partial,
      $.import_greedy,
      $.export_stmt,
      $.continue_stmt,
      $.break_stmt,
      $.return_stmt,
      $.by_instinct,
    ),

    import_total: $ =>
      seq(
        KW.IMPORT_MODULE_KW,
        KW.IMPORT_MODULE_SND_KW,
        field("module", $._name),
        optional(seq(KW.IMPORT_RENAME_KW, KW.IMPORT_RENAME_SND_KW, field("rename", $.ident))),
        KW.END_STMT_KW,
      ),

    import_greedy: $ =>
      seq(
        KW.IMPORT_MODULE_KW,
        KW.IMPORT_MODULE_SND_KW,
        field("module", $._name),
        KW.IMPORT_GREEDY_KW,
        KW.END_STMT_KW,
      ),

    import_partial: $ =>
      seq(
        KW.IMPORT_MODULE_KW,
        KW.IMPORT_MODULE_SND_KW,
        field("module", $._name),
        KW.IMPORT_BLOCK_START_KW,
        repeat($._import_item),
        KW.IMPORT_BLOCK_END_KW,
      ),

    _import_item: $ =>
      choice(
        $.import_take,
        $.import_disguise,
        $.import_total,
        $.import_partial,
        $.import_greedy,
      ),

    import_take: $ =>
      seq(
        KW.IMPORT_TAKE_KW,
        field("kind", $.import_kind),
        field("name", $.ident),
        KW.END_STMT_KW,
      ),

    import_disguise: $ =>
      seq(
        KW.IMPORT_DISGUISE_KW,
        field("kind", $.import_kind),
        field("name", $.ident),
        KW.IMPORT_DISGUISE_TO_KW,
        field("rename", $.ident),
        KW.END_STMT_KW,
      ),

    export_stmt: $ =>
      seq(
        KW.EXPORT_KW,
        KW.IMPORT_BLOCK_START_KW,
        repeat($.export_give),
        KW.IMPORT_BLOCK_END_KW,
      ),

    export_give: $ =>
      seq(
        KW.EXPORT_GIVE_KW,
        field("kind", $.import_kind),
        field("name", $._name),
        KW.END_STMT_KW,
      ),

    import_kind: _ =>
      choice(
        KW.IMPORT_KIND_VARIABLE_KW,
        KW.IMPORT_KIND_FUNCTION_KW,
        KW.IMPORT_KIND_TYPE_KW,
        KW.IMPORT_KIND_SKILL_KW,
        KW.IMPORT_KIND_MODULE_KW,
      ),

    continue_stmt: _ => seq(KW.CONTINUE_STMT_KW, KW.END_STMT_KW),
    break_stmt: _ => seq(KW.BREAK_STMT_KW, KW.END_STMT_KW),
    return_stmt: $ => seq(KW.RETURN_STMT_KW, optional($._expr), KW.END_STMT_KW),
    by_instinct: _ => seq("BY", "INSTINCT", KW.END_STMT_KW),

    var_decl: $ =>
      seq(
        KW.VARIABLE_DECLARATION_KW,
        field("name", $._pattern),
        optional(seq(KW.VARIABLE_TYPE_START_KW, field("type", $.type))),
        choice(KW.VARIABLE_REASIGNMENT_KW, KW.UNPACK_KW),
        field("value", $._expr),
        KW.END_STMT_KW,
      ),

    var_decl_reass: $ =>
      seq(
        field("name", choice($.ident, $.index_expr)),
        choice(KW.VARIABLE_REASIGNMENT_KW, "+=", "-=", "*=", "/="),
        field("value", $._expr),
        KW.END_STMT_KW,
      ),

    struct_reass: $ =>
      seq(
        $.ident,
        KW.STRUCT_FIELD_ACCESS_KW,
        $.ident,
        KW.STRUCT_FIELD_ASSIGNMENT_KW,
        $._expr,
        KW.STRUCT_FIELD_END_KW,
      ),

    invoke_fn: $ =>
      seq(KW.FUNCTION_INVOCATION_START_KW, choice($.method_call, $.fn_call), KW.END_STMT_KW),

    block_stmt: $ =>
      seq(KW.BLOCK_STATEMENT_START_KW, repeat($._statement), KW.BLOCK_STATEMENT_END_KW),

    for_stmt: $ =>
      seq(
        KW.FOR_START_KW,
        KW.FOR_CONDITION_START_KW,
        $.var_decl,
        $._expr, KW.END_STMT_KW,
        $.var_decl_reass,
        KW.FOR_CONDITION_END_KW,
        KW.FOR_BODY_START_KW,
        repeat($._statement),
        KW.FOR_END_KW,
      ),

    if_stmt: $ =>
      seq(
        KW.IF_STATEMENT_START_KW,
        field("condition", $._expr),
        KW.IF_STATEMENT_BODY_START_KW,
        field("if_body", repeat($._statement)),
        KW.IF_STATEMENT_END_KW,
      ),

    while_stmt: $ =>
      seq(
        KW.WHILE_STATEMENT_START_KW,
        $._expr,
        KW.WHILE_STATEMENT_BODY_START_KW,
        repeat($._statement),
        KW.WHILE_STATEMENT_END_KW,
      ),

    when_stmt: $ =>
      seq(
        KW.WHEN_STATEMENT_START_KW,
        $._expr,
        KW.WHEN_STATEMENT_BODY_START_KW,
        repeat($.when_branch),
        KW.WHEN_STATEMENT_BODY_END_KW,
      ),

    when_branch: $ =>
      seq(
        choice(
          seq(KW.WHEN_STATEMENT_TYPE_START_KW, $.type),
          $._pattern,
        ),
        repeat(seq(KW.WHEN_STATEMENT_CONDITION_START_KW, $._expr)),
        KW.WHEN_STATEMENT_CONDITION_END_KW,
        repeat($._statement),
        KW.WHEN_STATEMENT_BRANCH_END_KW,
      ),

    enum_decl_stmt: $ =>
      seq(
        KW.ENUM_START_KW,
        field("enum", $.ident),
        optional($.generic),
        repeat(seq(
          field("enum_instance", $.ident),
          optional(seq("(", sep1($.type, ","), ")")),
          ";",
        )),
        KW.ENUM_END_KW,
      ),

    struct_decl: $ =>
      seq(
        KW.STRUCT_KW,
        field("struct", $.ident),
        optional($.generic),
        KW.STRUCT_DECL_KW,
        repeat(seq(
          KW.STRUCT_FIELD_DECL_KW,
          field("field", $.ident),
          ":",
          $.type,
          KW.STRUCT_FIELD_END_KW,
        )),
        KW.STRUCT_END_KW,
      ),

    type_alias: $ =>
      seq(
        KW.TYPE_ALIAS_KW,
        field("name", $.ident),
        optional($.generic),
        KW.ASSIGNMENT_KW,
        $.type,
        KW.END_STMT_KW,
      ),

    skill_stmt: $ =>
      seq(
        KW.SKILL_DECL_KW,
        field("name", $.ident),
        optional($.generic),
        optional(seq(KW.SKILL_PREREQUISITE_KW, sep1(field("prerequisite", $.ident), KW.SKILL_PREREQUISITE_SEP_KW))),
        KW.SKILL_DECL_BODY_START_KW,
        repeat($._statement),
        KW.SKILL_DECL_BODY_END_KW,
      ),

    skill_impl_stmt: $ =>
      seq(
        $.type,
        KW.SKILL_IMPL_KW,
        field("skill", $.ident),
        optional($.type_args),
        KW.SKILL_IMPL_BODY_START_KW,
        repeat($._statement),
        KW.SKILL_IMPL_BODY_END_KW,
      ),

    fn_decl: $ =>
      seq(
        optional(KW.NATIVE_FUNCTION_KW),
        KW.FUNCTION_DECLARATION_KW,
        field("function", $.ident),
        optional($.generic),
        KW.FUNCTION_PARAMETERS_START_KW,
        field("parameters", sep0($.type, KW.FUNCTION_PARAMETERS_DELIMITER_KW)),
        KW.FUNCTION_PARAMETERS_END_KW,
        optional(seq(":", field("return_type", $.type))),
        KW.END_STMT_KW,
      ),

    fn_impl: $ =>
      seq(
        KW.FUNCTION_IMPLEMENTATION_KW,
        field("function", $.ident),
        KW.FUNCTION_PARAMETERS_START_KW,
        field("parameters", sep0($.param, KW.FUNCTION_PARAMETERS_DELIMITER_KW)),
        KW.FUNCTION_PARAMETERS_END_KW,
        choice(
          seq(KW.FUNCTION_IMPLEMENTATION_START_KW, repeat($._statement), KW.FUNCTION_BODY_END_KW),
          $._statement,
        ),
      ),

    param: $ =>
      seq(
        field("name", $.ident),
        optional(seq(KW.VARIABLE_REASIGNMENT_KW, field("default", $._expr))),
      ),

    generic: $ =>
      seq(
        KW.FUNCTION_GENERICS_START_KW,
        sep1($.generic_param, KW.FUNCTION_GENERICS_DELIMITER_KW),
        KW.FUNCTION_GENERICS_END_KW,
      ),

    generic_param: $ =>
      seq(field("name", $.ident), optional(seq(KW.FUNCTION_GENERIC_SKILL_KW, field("skill", $.ident)))),

    _pattern: $ =>
      choice(
        $.ident,
        $.int,
        $.float,
        $.bool,
        $.string,
        $.enum,
        $.tuple_pattern,
        $.list_pattern,
      ),

    tuple_pattern: $ =>
      seq(KW.TUPLE_START_KW, $._pattern, repeat1(seq(KW.TUPLE_DELIMITER_KW, $._pattern)), KW.TUPLE_END_KW),

    list_pattern: $ =>
      seq(
        KW.LIST_START_KW,
        sep0(choice($._pattern, $.spread_pattern, $.field_pattern), KW.LIST_DELIMITER_KW),
        KW.LIST_END_KW,
      ),

    spread_pattern: $ => seq(KW.LIST_UNPACKING_KW, $.ident),
    field_pattern: $ => seq(optional(field("binding", $.ident)), KW.STRUCT_FIELD_ACCESS_KW, field("field", $.ident)),

    _expr: $ =>
      choice(
        $.int,
        $.float,
        $.bool,
        $.string,
        $.nil,
        $._name,
        $.binop,
        $.unary_expr,
        $.method_call,
        $.postfix_expr,
        $.index_expr,
        $.group,
        $.list_lit,
        $.enum,
        $.tuple,
        $.struct_index,
        $.struct,
        $.fn_call,
      ),

    _receiver: $ =>
      choice(
        $.int,
        $.float,
        $.bool,
        $.string,
        $.nil,
        $._name,
        $.group,
        $.list_lit,
        $.enum,
        $.tuple,
        $.struct_index,
        $.struct,
        $.fn_call,
      ),

    qualified_ident: $ => prec.left(seq($.ident, repeat1(seq(KW.MODULE_PATH_KW, $.ident)))),

    _name: $ => choice($.qualified_ident, $.ident),

    method_call: $ =>
      seq(
        $.fn_call,
        KW.FUNCTION_RECEIVER_KW,
        field("receiver", $._receiver),
        optional(seq(KW.FUNCTION_RECEIVER_SKILL_KW, field("skill", $._name))),
      ),

    fn_call: $ =>
      seq(
        field("function", $._name),
        KW.FUNCTION_PARAMETERS_START_KW,
        field("args", sep0($._expr, KW.FUNCTION_PARAMETERS_DELIMITER_KW)),
        KW.FUNCTION_PARAMETERS_END_KW,
      ),

    struct: $ =>
      seq(
        KW.STRUCT_KW,
        field("struct", $._name),
        optional($.type_args),
        KW.STRUCT_START_KW,
        repeat(seq(
          KW.STRUCT_FIELD_IMPL_KW,
          field("field", $.ident),
          KW.STRUCT_FIELD_ASSIGNMENT_KW,
          field("value", $._expr),
          KW.STRUCT_FIELD_END_KW,
        )),
        KW.STRUCT_END_KW,
      ),

    struct_index: $ => seq($.ident, KW.STRUCT_FIELD_ACCESS_KW, $.ident),

    tuple: $ => seq(KW.TUPLE_START_KW, $._expr, repeat1(seq(KW.TUPLE_DELIMITER_KW, $._expr)), KW.TUPLE_END_KW),

    enum: $ =>
      seq(
        $._name,
        KW.ENUM_INDEXING_KW,
        $.ident,
        optional(seq("(", sep1($._expr, ","), ")")),
      ),

    list_lit: $ => seq(KW.LIST_START_KW, sep0($._expr, KW.LIST_DELIMITER_KW), KW.LIST_END_KW),

    group: $ => seq(KW.GROUP_START_KW, $._expr, KW.GROUP_END_KW),

    binop: $ =>
      choice(
        prec.left(6, seq($._expr, KW.POW_KW, $._expr)),
        prec.left(5, seq($._expr, choice(KW.MUL_KW, KW.DIV_KW, KW.MOD_KW), $._expr)),
        prec.left(4, seq($._expr, choice(KW.ADD_KW, KW.SUB_KW), $._expr)),
        prec.left(3, seq($._expr, choice(KW.EQ_KW, KW.NEQ_KW, KW.LT_KW, KW.GT_KW, KW.LEQ_KW, KW.GEQ_KW), $._expr)),
        prec.left(2, seq($._expr, choice(KW.AND_KW, KW.OR_KW), $._expr)),
      ),

    unary_expr: $ => prec(7, seq(choice(KW.NEGATION_KW, KW.SUB_KW), $._expr)),

    index_expr: $ => prec(9, seq($._expr, KW.INDEX_START_KW, $._expr, KW.INDEX_END_KW)),

    postfix_expr: $ => prec(8, seq($._expr, choice(KW.INCR_KW, KW.DECR_KW))),

    int: _ => /[0-9]+/,

    float: _ => /[0-9]*\.[0-9]+F?/,

    bool: _ => choice("TRUE", "FALSE"),

    nil: _ => KW.NIL_VAL_KW,

    string: _ => /"[^"]*"/,

    ident: _ => /[a-zA-Z_][a-zA-Z0-9_]*/,

    comment: _ => token(seq(KW.SINGLE_LINE_COMMENT_KW, /[^\n]*/)),

    multi_line_comment: _ => token(/-#([^#]|#[^-])*#-/),

    type: $ =>
      choice(
        KW.INT_TYPE_KW,
        KW.FLOAT_TYPE_KW,
        KW.BOOL_TYPE_KW,
        KW.STR_TYPE_KW,
        KW.NIL_TYPE_KW,
        KW.SELF_TYPE_KW,
        $.tuple_type,
        $.list_type,
        $.enum_type,
        $.fn_type,
      ),

    list_type: $ => seq(KW.LIST_START_KW, $.type, KW.LIST_END_KW),

    tuple_type: $ =>
      seq(KW.TUPLE_START_KW, $.type, repeat1(seq(KW.TUPLE_DELIMITER_KW, $.type)), KW.TUPLE_END_KW),

    enum_type: $ =>
      seq(
        field("enum", $._name),
        optional(seq(KW.ENUM_INDEXING_KW, field("enum_instance", $.ident))),
        optional($.type_args),
      ),

    type_args: $ => seq("[", sep1($.type_arg, KW.FUNCTION_GENERICS_DELIMITER_KW), "]"),

    type_arg: $ => seq($.type, optional(seq(KW.FUNCTION_GENERIC_SKILL_KW, field("skill", $.ident)))),

    fn_type: $ =>
      seq(
        KW.FUNCTION_TYPE_START_KW,
        $.type,
        repeat(seq(KW.FUNCTION_TYPE_ARROW_KW, $.type)),
        KW.FUNCTION_TYPE_END_KW,
      ),
  },
});

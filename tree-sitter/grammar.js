/**
 * @file Basic2: Electric Boogaloo
 * @author Neelzee <nilsien2001>
 * @license MIT
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

import * as KW from "./keywords.js";

export default grammar({
  name: "basic2",

  extras: $ => [/\s/, $.comment],

  word: $ => $.ident,

  rules: {
    source_file: $ => seq(
      seq(KW.BEGIN_MODULE_KW, KW.MODULE_KW, field("module_name", $.ident)),
      repeat($._statement),
      seq(KW.MODULE_KW, field("module_name", $.ident), KW.END_MODULE_KW),
    ),

    _statement: $ => choice(
      $.var_decl,
      $.invoke_fn,
      $.block_stmt,
      $.for_stmt,
      $.fn_decl,
      $.fn_impl,
      $.if_stmt,
    ),

    if_stmt: $ =>
      seq(
        KW.IF_STATEMENT_START_KW,
        field("condition", $.expr),
        KW.IF_STATEMENT_BODY_START_KW,
        field("if-body", repeat($._statement)),
        KW.IF_STATEMENT_END_KW,
      ),

    _args_default: $ =>
      field(
        "argument",
        seq(
          $.ident,
          optional(seq(KW.VARIABLE_REASIGNMENT_KW, $._expr))
        )
      ),

    _fn_impl_start: $ =>
      seq(
        KW.FUNCTION_IMPLEMENTATION_KW,
        $.ident,
        field("arguments", optional(seq($._params_default, repeat(seq(KW.FUNCTION_PARAMETERS_DELIMITER_KW, $._params_default))))),
      ),

    fn_impl: $ =>
      choice(
        seq(
          $._fn_impl_start,
          KW.FUNCTION_IMPLEMENTATION_START_KW,
          repeat($._statement),
          "END"
        ),
        seq(
          $._fn_impl_start,
          $._statement
        ),
      ),

    _params_default: $ =>
      field(
        "parameter",
        seq(
          $.ident,
          optional(seq(":", $.type))
        )
      ),

    fn_decl: $ =>
      seq(
        KW.FUNCTION_DECLARATION_KW,
        field("function", $.ident),
        field("parameters", optional(seq($._params_default, repeat(seq(KW.FUNCTION_PARAMETERS_DELIMITER_KW, $._params_default))))),
        field("return-type", optional(seq(":", $.type)))
      ),

    for_stmt: $ =>
      seq(
        KW.FOR_START_KW,
        KW.FOR_CONDITION_START_KW,
        seq(
          $.var_decl,
          $.binop, ";",
          $.var_decl_reass,
        ),
        KW.FOR_CONDITION_END_KW,
        KW.FOR_BODY_START_KW,
        seq($._statement),
        "END",
      ),

    block_stmt: $ =>
      seq(
        KW.BLOCK_STATEMENT_START_KW,
        $._statement,
        KW.BLOCK_STATEMENT_END_KW
      ),

    var_decl_reass: $ =>
      seq(
        field("name", $.ident),
        optional(field("type", seq(KW.VARIABLE_TYPE_START_KW, $.type))),
        KW.VARIABLE_REASIGNMENT_KW,
        field("value", $._expr),
        KW.END_STMT_KW
      ),

    var_decl: $ =>
      seq(
        KW.VARIABLE_DECLARATION_KW,
        field("name", $.ident),
        optional(field("type", seq(KW.VARIABLE_TYPE_START_KW, $.type))),
        KW.VARIABLE_REASIGNMENT_KW,
        field("value", $._expr),
        KW.END_STMT_KW
      ),

    invoke_fn: $ =>
      seq(KW.FUNCTION_INVOCATION_START_KW, $.fn_call, KW.END_STMT_KW),

    fn_call: $ =>
      seq(
        field("function", $.ident),
        KW.FUNCTION_PARAMETERS_START_KW,
        field("args", optional(seq($._expr, repeat(seq(KW.FUNCTION_PARAMETERS_DELIMITER_KW, $._expr))))),
        KW.FUNCTION_PARAMETERS_END_KW
      ),

    _expr: $ =>
      choice($.int, $.float, $.bool, $.string, $.ident, $.binop, $.group),

    group: $ => seq(KW.GROUP_START_KW, $._expr, KW.GROUP_END_KW),

    binop: $ =>
      choice(
        prec.left(1, seq($._expr, choice("+", "-"), $._expr)),
        prec.left(2, seq($._expr, choice("*", "/"), $._expr)),
      ),

    int: _ => /[+-]?[1-9][0-9]*/,

    float: _ => /[+-]?[0-9]*\.[0-9]+F?/,
    
    bool: _ =>
      choice("TRUE", "FALSE"),

    string: _ => /"[^"]*"/,

    ident: _ => /[a-zA-Z_][a-zA-Z0-9_]*/,

    comment: _ => token(seq(KW.SINGLE_LINE_COMMENT_KW, /.*/)),

    multi_line_comment: _ => seq(
      KW.MULTI_LINE_COMMENT_START_KW,
      /.*/,
      KW.MULTI_LINE_COMMENT_END_KW
    ),

    type: $ =>
      choice(
        KW.INT_TYPE_KW,
        KW.FLOAT_TYPE_KW,
        KW.BOOL_TYPE_KW,
        KW.STR_TYPE_KW,
        $.tuple_tupe,
        $.list_type,
      ),
    
    list_type: $ =>
      seq(
        KW.LIST_START_KW,
        $.type,
        KW.LIST_END_KW
      ),

    tuple_type: $ =>
      seq(
        KW.TUPLE_START_KW,
        $.type,
        KW.TUPLE_DELIMITER_KW,
        $.type,
        KW.TUPLE_END_KW
      )
  }
});


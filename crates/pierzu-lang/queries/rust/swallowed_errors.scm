; Swallowed errors. A macro call (`let _ = write!(..)`) is not a call: its result is opaque.
; `.await` of a call is a call. `let _ = x.expect_err(..)` / `.unwrap_err()` panics when there is no error: a check, not a
; swallowed error. A block holding only a comment is not empty: the comment documents why the error is ignored.

((let_declaration
  pattern: "_"
  value: [
    (call_expression function: (_) @callee)
    (await_expression (call_expression function: (_) @callee))
    (parenthesized_expression (call_expression function: (_) @callee))
  ]
  (#not-match? @callee "\\.\\s*(expect_err|unwrap_err)$")) @match
  (#set! severity "Warning")
  (#set! message "`let _ =` discards the result of a call"))

((let_declaration
  pattern: "_"
  value: (try_expression [
    (call_expression function: (_) @callee)
    (await_expression (call_expression function: (_) @callee))
  ]?)) @match
  (#set! severity "Warning")
  (#set! message "`let _ =` discards the value of `?`"))

((expression_statement
  (call_expression
    function: (field_expression
      value: [
        (call_expression function: (_) @callee)
        (await_expression (call_expression function: (_) @callee))
      ]?
      field: (field_identifier) @_ok
      (#eq? @_ok "ok"))
    arguments: (arguments) @_args
    (#match? @_args "^\\(\\s*\\)$"))) @match
  (#set! severity "Warning")
  (#set! message "`.ok();` discards the error"))

((match_arm
  pattern: (match_pattern
    .
    (tuple_struct_pattern
      type: [(identifier) (scoped_identifier)] @_err
      ["_" (remaining_field_pattern)])
    .)
  value: [(block) (unit_expression)] @_body
  (#match? @_err "(^|::)Err$")
  (#match? @_body "^(\\{\\s*\\}|\\(\\s*\\))$")) @match
  (#set! severity "Warning")
  (#set! message "an `Err` arm that does nothing ignores the error"))

((if_expression
  condition: (let_condition
    pattern: (tuple_struct_pattern
      type: [(identifier) (scoped_identifier)] @_err
      ["_" (remaining_field_pattern)])
    value: (call_expression function: (_) @callee)?)
  consequence: (block) @_body
  !alternative
  (#match? @_err "(^|::)Err$")
  (#match? @_body "^\\{\\s*\\}$")) @match
  (#set! severity "Warning")
  (#set! message "`if let Err(_) = .. {}` ignores the error"))

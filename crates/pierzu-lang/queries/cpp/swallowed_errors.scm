; Swallowed errors (spec C4, ER-01). A body holding only a comment is not empty: the comment documents why
; the error is ignored.

((catch_clause
  body: (compound_statement) @_body
  (#match? @_body "^\\{[\\s;]*\\}$")) @match
  (#set! severity "Warning")
  (#set! message "an empty `catch` swallows the exception"))

; `static_cast<void>(..)` is not this form.
((expression_statement
  (cast_expression
    type: (type_descriptor) @_void
    value: [
      (call_expression function: (_) @callee)
      (parenthesized_expression (call_expression function: (_) @callee))
    ]
    (#eq? @_void "void"))) @match
  (#set! severity "Info")
  (#set! message "`(void)` discards the result of a call"))

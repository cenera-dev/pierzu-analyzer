; Panicking shortcuts: calls that end the program. Member calls (`app.exit()`) and other namespaces
; (`ui::exit()`) are not these functions; `throw` and `.value()` are not reported.

; Unqualified, or in the global namespace (`::exit(1)`).
((call_expression
  function: [
    (identifier) @_name
    (qualified_identifier !scope name: (identifier) @_name)
  ]
  (#any-of? @_name "abort" "terminate" "exit" "quick_exit" "_Exit")) @match
  (#set! severity "Warning")
  (#set! message "the call ends the program"))

((call_expression
  function: (qualified_identifier
    scope: (namespace_identifier) @_std
    name: (identifier) @_name)
  (#eq? @_std "std")
  (#any-of? @_name "abort" "terminate" "exit" "quick_exit" "_Exit")) @match
  (#set! severity "Warning")
  (#set! message "the call ends the program"))

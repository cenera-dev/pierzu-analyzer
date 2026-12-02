; Unsafe code and type escapes.

((call_expression
  function: (template_function
    name: (identifier) @_cast
    (#any-of? @_cast "reinterpret_cast" "const_cast"))) @match
  (#set! severity "Warning")
  (#set! message "`reinterpret_cast` / `const_cast` bypasses the type system"))

; The non-const overload that calls the const one and removes `const` from its result: a call or `[]` on
; `static_cast<const X&>(*this)` or `std::as_const(*this)` (also `as_const` alone). One pattern per receiver: a
; predicate on a capture an alternation left empty would pass. `@exclude` marks only the `const_cast` name, where the
; Warning above starts, so a finding inside the operand is still reported.
((call_expression
  function: (template_function name: (identifier) @exclude (#eq? @exclude "const_cast"))
  arguments: (argument_list
    (call_expression
      function: (field_expression
        argument: (call_expression
          function: (template_function
            name: (identifier) @_static (#eq? @_static "static_cast")
            arguments: (template_argument_list
              (type_descriptor (type_qualifier) @_const declarator: (abstract_reference_declarator))))
          arguments: (argument_list . (pointer_expression operator: "*" argument: (this)) .))
        operator: "."))))
  (#eq? @_const "const"))

((call_expression
  function: (template_function name: (identifier) @exclude (#eq? @exclude "const_cast"))
  arguments: (argument_list
    (subscript_expression
      argument: (call_expression
        function: (template_function
          name: (identifier) @_static (#eq? @_static "static_cast")
          arguments: (template_argument_list
            (type_descriptor (type_qualifier) @_const declarator: (abstract_reference_declarator))))
        arguments: (argument_list . (pointer_expression operator: "*" argument: (this)) .)))))
  (#eq? @_const "const"))

((call_expression
  function: (template_function name: (identifier) @exclude (#eq? @exclude "const_cast"))
  arguments: (argument_list
    (call_expression
      function: (field_expression
        argument: (call_expression
          function: (_) @_as_const
          arguments: (argument_list . (pointer_expression operator: "*" argument: (this)) .))
        operator: "."))))
  (#any-of? @_as_const "as_const" "std::as_const" "::std::as_const"))

((call_expression
  function: (template_function name: (identifier) @exclude (#eq? @exclude "const_cast"))
  arguments: (argument_list
    (subscript_expression
      argument: (call_expression
        function: (_) @_as_const
        arguments: (argument_list . (pointer_expression operator: "*" argument: (this)) .)))))
  (#any-of? @_as_const "as_const" "std::as_const" "::std::as_const"))

; `(void)x` only discards a value (see swallowed errors).
((cast_expression
  type: (type_descriptor) @_type
  (#not-eq? @_type "void")) @match
  (#set! severity "Warning")
  (#set! message "C-style cast"))

; Integer types (`unsigned`, `long long`... too); not `char`, `bool`, `void`, `float`, `double` or `long double`.
; Two patterns: the predicate differs per type node, and a predicate on a capture an alternation left empty would pass.
((call_expression
  function: (template_function
    name: (identifier) @_cast
    (#eq? @_cast "static_cast")
    arguments: (template_argument_list
      (type_descriptor . type: (primitive_type) @_type .)))
  (#any-of? @_type
    "int" "size_t" "ssize_t" "ptrdiff_t" "intptr_t" "uintptr_t"
    "int8_t" "int16_t" "int32_t" "int64_t" "uint8_t" "uint16_t" "uint32_t" "uint64_t")) @match
  (#set! severity "Info")
  (#set! message "`static_cast` to a number type can truncate the value"))

((call_expression
  function: (template_function
    name: (identifier) @_cast
    (#eq? @_cast "static_cast")
    arguments: (template_argument_list
      (type_descriptor . type: (sized_type_specifier) @_type .)))
  (#not-match? @_type "\\b(char|double)\\b")) @match
  (#set! severity "Info")
  (#set! message "`static_cast` to a number type can truncate the value"))

((gnu_asm_expression) @match
  (#set! severity "Warning")
  (#set! message "inline assembly"))

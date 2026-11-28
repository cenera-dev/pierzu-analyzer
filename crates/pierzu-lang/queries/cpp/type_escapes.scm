; Unsafe code and type escapes (spec C4, EH-01).

((call_expression
  function: (template_function
    name: (identifier) @_cast
    (#any-of? @_cast "reinterpret_cast" "const_cast"))) @match
  (#set! severity "Warning")
  (#set! message "`reinterpret_cast` / `const_cast` bypasses the type system"))

; `(void)x` only discards a value (see swallowed errors).
((cast_expression
  type: (type_descriptor) @_type
  (#not-eq? @_type "void")) @match
  (#set! severity "Warning")
  (#set! message "C-style cast"))

; Integer and floating-point types (`unsigned`, `long long`... too); not `char`, `bool` or `void`. Two patterns:
; the predicate differs per type node, and a predicate on a capture an alternation left empty would pass.
((call_expression
  function: (template_function
    name: (identifier) @_cast
    (#eq? @_cast "static_cast")
    arguments: (template_argument_list
      (type_descriptor . type: (primitive_type) @_type .)))
  (#any-of? @_type
    "int" "float" "double" "size_t" "ssize_t" "ptrdiff_t" "intptr_t" "uintptr_t"
    "int8_t" "int16_t" "int32_t" "int64_t" "uint8_t" "uint16_t" "uint32_t" "uint64_t")) @match
  (#set! severity "Info")
  (#set! message "`static_cast` to a number type can truncate the value"))

((call_expression
  function: (template_function
    name: (identifier) @_cast
    (#eq? @_cast "static_cast")
    arguments: (template_argument_list
      (type_descriptor . type: (sized_type_specifier) @_type .)))
  (#not-match? @_type "char$")) @match
  (#set! severity "Info")
  (#set! message "`static_cast` to a number type can truncate the value"))

((gnu_asm_expression) @match
  (#set! severity "Warning")
  (#set! message "inline assembly"))

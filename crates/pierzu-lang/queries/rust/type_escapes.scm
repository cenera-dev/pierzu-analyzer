; Unsafe code and type escapes (spec EH-01). Token trees of macros hold no expressions, so nothing inside a
; macro call matches.

; The keyword is the key, so editing inside the block keeps the fingerprint.
((unsafe_block "unsafe" @key) @match
  (#set! severity "Warning")
  (#set! message "`unsafe` block"))

((function_item
  (function_modifiers "unsafe") @key
  name: (_) @key) @match
  (#set! severity "Warning")
  (#set! message "`unsafe fn`"))

((impl_item
  "unsafe" @key
  trait: (_)? @key
  type: (_) @key) @match
  (#set! severity "Warning")
  (#set! message "`unsafe impl`"))

((call_expression
  function: [
    (identifier) @_name
    (scoped_identifier name: (identifier) @_name)
    (generic_function function: [
      (identifier) @_name
      (scoped_identifier name: (identifier) @_name)
    ])
  ]
  (#any-of? @_name "transmute" "transmute_copy")) @match
  (#set! severity "Error")
  (#set! message "`transmute` reinterprets the bits of a value as another type"))

((type_cast_expression
  type: (primitive_type) @_type
  (#any-of? @_type
    "u8" "u16" "u32" "u64" "u128" "usize"
    "i8" "i16" "i32" "i64" "i128" "isize"
    "f32" "f64")) @match
  (#set! severity "Info")
  (#set! message "`as` cast to a number type can truncate the value"))

; Panicking shortcuts. `unwrap_or*`, `unwrap_err`, `expect_err`, `assert!` and `unreachable!` are not listed.
; Calls inside macro arguments (`println!("{}", x.unwrap())`) are not seen: macros are opaque.
; The method name is the reported node, so a chain split over lines points at its `.unwrap()` line, and the
; key (name and arguments) doesn't change when the receiver does.

((call_expression
  function: (field_expression field: (field_identifier) @match @key)
  arguments: (arguments) @key @_arguments
  (#eq? @match "unwrap")
  (#match? @_arguments "^\\(\\s*\\)$")) @_call
  (#set! severity "Warning")
  (#set! message "`.unwrap()` panics on `None` / `Err`"))

((call_expression
  function: (field_expression field: (field_identifier) @match @key)
  arguments: (arguments) @key
  (#eq? @match "expect")) @_call
  (#set! severity "Info")
  (#set! message "`.expect(..)` panics on `None` / `Err`"))

; `self.expect(Token::Semi)?` is a parser's own method returning a `Result`, not a panic.
(try_expression
  (call_expression
    function: (field_expression
      field: (field_identifier) @exclude
      (#any-of? @exclude "unwrap" "expect"))))

((macro_invocation
  macro: [
    (identifier) @_macro
    (scoped_identifier name: (identifier) @_macro)
  ]
  (#eq? @_macro "panic")) @match
  (#set! severity "Warning")
  (#set! message "`panic!`"))

; A panic in a `const` / `static` initializer or a `const` block fails the build, not the program; a closure
; there (`LazyLock::new(|| ..)`) runs when the program does.
(const_item) @exclude
(static_item) @exclude
(const_block) @exclude
(closure_expression) @include

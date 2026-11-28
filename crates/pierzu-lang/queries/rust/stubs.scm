; Stubs and placeholders. `unreachable!` is not a stub.

((macro_invocation
  macro: [
    (identifier) @_macro
    (scoped_identifier name: (identifier) @_macro)
  ]
  (#any-of? @_macro "todo" "unimplemented")) @match
  (#set! severity "Error")
  (#set! message "unfinished code (`todo!` / `unimplemented!`)"))

; Case-sensitive whole words.
([(line_comment) (block_comment)] @match
  (#match? @match "\\b(TODO|FIXME|XXX|HACK)\\b")
  (#set! severity "Info")
  (#set! message "marker comment (TODO, FIXME, XXX, HACK)"))

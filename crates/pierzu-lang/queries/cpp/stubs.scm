; Stubs and placeholders.

; A string literal anywhere in the thrown expression that says "not (yet) implemented" / "unimplemented", in
; any case.
((throw_statement) @match
  (#has-descendant? @match "string_literal" "(?i)(not\\s+(yet\\s+)?|un)implemented")
  (#set! severity "Error")
  (#set! message "unfinished code (throws \"not implemented\")"))

; Case-sensitive whole words.
((comment) @match
  (#match? @match "\\b(TODO|FIXME|XXX|HACK)\\b")
  (#set! severity "Info")
  (#set! message "marker comment (TODO, FIXME, XXX, HACK)"))

# CX-03 Nesting depth: fixtures

Default thresholds: warn >= 4, error >= 6. Only units at or above warn appear in `expected.json`.

- `file` is relative to this folder, with `/` separators.
- `line` is the **line of the deepest construct**, as the spec says for CX-03: the construct whose body is at
  the maximum depth (the line where that `if` / `while` / closure / `unsafe` / `do` starts). Every fixture has a
  single deepest construct, so there is no tie to break.
- **Rust module path:** fixture files are not inside a crate, so the module path of a fixture file is its
  **file stem**, whatever folder it is in (`positive/cx03_at_warn.rs` -> `cx03_at_warn`). The rest of the name
  follows METRICS_SPEC §1.2 (`cx03_above_warn::Decoder::run`).
- **C++ names** follow METRICS_SPEC C1: namespaces and classes only, never the file path (`codec::Decoder::run`).

Each comment gives the depth of the body of the construct on that line. The function body is depth 0.

## Readings of the spec these fixtures rely on

The spec does not say these explicitly. The fixtures pick the conservative reading (the lower value):

- C++: a `catch` body is a sibling of the `try` body, so both sit one level below the `try` statement
  (`cx03_edge_try_catch.cpp`, `cx03_at_error.cpp`). This mirrors `else if`, which does not add depth.
- C++: statements under a `case` / `default` label are at the depth of the switch body. Labels add nothing.
- No fixture puts a construct inside a plain `else` block, so the depth there does not matter yet.

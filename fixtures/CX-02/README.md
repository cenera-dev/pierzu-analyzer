# CX-02 Cognitive complexity: fixtures

Default thresholds: warn >= 15, error >= 25. Only units at or above warn appear in `expected.json`.

- `file` is relative to this folder, with `/` separators.
- `line` is the line of the function name.
- **Rust module path:** fixture files are not inside a crate, so the module path of a fixture file is its
  **file stem**, whatever folder it is in (`positive/cx02_at_warn.rs` -> `cx02_at_warn`). The rest of the name
  follows METRICS_SPEC §1.2 (`cx02_above_warn::Tree::depth`).
- **C++ names** follow METRICS_SPEC C1: namespaces and classes only, never the file path (`tree::Node::depth`).

Each file's header comment gives the expected value; inline comments show every increment and the nesting
level `(nN)` of each structural construct.

## Readings of the spec these fixtures rely on

The spec does not say these explicitly. The fixtures pick the conservative reading (the lower value):

- The `else` block of a Rust `let ... else` is not an extra flat +1. The `let ... else` itself counts
  +1 + nesting (`cx02_at_error.rs`).
- No fixture nests a construct inside an `else` / `else if` body, so the nesting level there does not matter yet.
- Match guards and `if let` chains are not used, so their CX-02 treatment is not tested yet.

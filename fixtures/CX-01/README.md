# CX-01 Cyclomatic complexity: fixtures

Default thresholds: warn >= 10, error >= 20. Only units at or above warn appear in `expected.json`.

- `file` is relative to this folder, with `/` separators.
- `line` is the line of the function name.
- **Rust module path:** fixture files are not inside a crate, so the module path of a fixture file is its
  **file stem**, whatever folder it is in (`positive/cx01_at_warn.rs` -> `cx01_at_warn`). The rest of the name
  follows METRICS_SPEC §1.2 (`cx01_above_warn::Parser::next_token`, `cx01_at_error::<Token as Display>::fmt`).
- **C++ names** follow METRICS_SPEC C1: namespaces and classes only, never the file path (`geo::Parser::parse`;
  a free function outside any namespace is just `classify`).

Most fixtures sit exactly on a threshold, so a counting mistake in either direction changes the result:
counting too much changes the value, counting too little drops the finding or changes its severity.
Each file's header comment gives the expected value and the inline comments show every increment.

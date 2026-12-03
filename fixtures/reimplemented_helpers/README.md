# Reimplemented helpers: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. The fixture harness runs a metric on one folder, without a base. This metric
compares a change with its base, so it must report nothing here: `expected.json` is empty, and `negative/` holds near
copies that a check with `--changed-since` reports when one of them is new.

Every C++ file compiles with MSVC (`cl /std:c++latest /EHsc /c`).

The rules with a base (new functions, renamed functions, clone groups, test code) are tested on real repositories in
`crates/pierzu-cli/tests/changed_since.rs`, and on the engine in `crates/pierzu-metrics/src/reimplemented_helpers.rs`.

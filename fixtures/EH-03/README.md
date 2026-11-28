# EH-03 Skipped tests — fixtures

Presence rule, PerFile, **runs on test code only**. Rust (`.rs`) and C++ (`.cpp`, spec C4).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/eh03_ignored_test.rs` → `eh03_ignored_test`).
- **File unit (C++)**: the **file name with extension** (`eh03_gtest_skip.cpp`).
- **`line`**: the `#[ignore]` attribute line (Rust); the `TEST(...)` line for a `DISABLED_` name, the
  `GTEST_SKIP()` line, the comment line for a commented-out test.
- **`file`**: relative to this folder, `/` separators.
- **Test code**: `#[cfg(test)]` items, functions with a `test` attribute, any path with a `tests/` component.
  All C++ positives live in `positive/tests/` so the whole file is test code: a top-level comment or the
  `DISABLED_` name in the `TEST(...)` header is then test code whether or not "the body of a test macro"
  is read to include its header line.

## Choices where the spec is silent (conservative: fewer findings)

- Outside test code nothing is reported, not even a commented-out test
  (`negative/eh03_commented_test_outside_test_code.rs`, `negative/eh03_outside_test_code.cpp`).
- `#[ignore]` on a function without a test attribute is not a skipped test.
- The comment regex is applied literally: `// #[tokio::test(flavor = "multi_thread")]`, `/// #[test]` and
  `/* #[test] */` do not match (`negative/eh03_comment_lookalikes.rs`).
- Only the **test name** (second argument) is checked for `DISABLED_`; a `DISABLED_` suite name is not covered.

## Not covered: Catch2 `[.]` / `[!hide]` tags and `doctest::skip()`

`TEST_CASE("name", "[.]") { ... }` does not parse as a `function_definition` in tree-sitter-cpp 0.23.4: the
string arguments make it an `expression_statement` with a `MISSING ";"` node followed by a bare
`compound_statement`. Fixtures must parse without `ERROR`/`MISSING` nodes, so these two counting rules have no
fixture. The same parse problem means C1 cannot recognise Catch2/doctest test bodies as test code; the spec
needs a decision (e.g. recognise the `expression_statement` + `compound_statement` pair).

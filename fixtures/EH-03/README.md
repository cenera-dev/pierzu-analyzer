# EH-03 Skipped tests — fixtures

Presence rule, PerFile, **runs on test code only**. Rust (`.rs`) and C++ (`.cpp`, spec C4).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/eh03_ignored_test.rs` → `eh03_ignored_test`).
- **File unit (C++)**: the **file name with extension** (`eh03_gtest_skip.cpp`).
- **`line`**: the `#[ignore]` attribute line (Rust); the `TEST(...)` line for a `DISABLED_` name, the
  `GTEST_SKIP()` line, the `TEST_CASE(...)` line for a hidden Catch2 tag, the `doctest::skip()` line, the
  comment line for a commented-out test.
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

## Catch2 `[.]` / `[!hide]` tags and `doctest::skip()`

`TEST_CASE("name", "[.]") { ... }` parses as an `expression_statement` with a `MISSING ";"` followed by a bare
`compound_statement`; spec C1 (2026-11-28) accepts that MISSING `;` for known test macros, so these fixtures
parse. `positive/tests/eh03_catch2_hidden_tag.cpp` covers `[.]`, `[!hide]` and `[!HIDE]` (tags compared
case-insensitively, as Catch2 does); `positive/tests/eh03_doctest_skip.cpp` covers `doctest::skip()`;
`negative/tests/eh03_catch2_doctest_running.cpp` has a non-hiding tag (`[fast]`), no tag, and no skip.
Not covered (spec silent): other dot tags such as `[.slow]`, and `doctest::skip(false)`.

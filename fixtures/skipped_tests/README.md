# Skipped tests — fixtures

Presence rule, PerFile, **runs on test code only**. Rust (`.rs`) and C++ (`.cpp`).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/skipped_tests_ignored_test.rs` → `skipped_tests_ignored_test`).
- **File unit (C++)**: the **file name with extension** (`skipped_tests_gtest_skip.cpp`).
- **`line`**: the `#[ignore]` attribute line (Rust); the `TEST(...)` line for a `DISABLED_` name, the
  `GTEST_SKIP()` line, the `TEST_CASE(...)` line for a hidden Catch2 tag, the `doctest::skip()` line, the
  comment line for a commented-out test.
- **`file`**: relative to this folder, `/` separators.
- **Test code**: `#[cfg(test)]` items, functions with a `test` attribute, any path with a `tests/` component.
  All C++ positives live in `positive/tests/` so the whole file is test code: a top-level comment or the
  `DISABLED_` name in the `TEST(...)` header is then test code whether or not "the body of a test macro"
  is read to include its header line.

## Choices where the counting rules are silent (conservative: fewer findings)

- Outside test code nothing is reported, not even a commented-out test
  (`negative/skipped_tests_commented_test_outside_test_code.rs`, `negative/skipped_tests_outside_test_code.cpp`).
- `#[ignore]` on a function without a test attribute is not a skipped test.
- The comment regex is applied literally: `// #[tokio::test(flavor = "multi_thread")]`, `/// #[test]` and
  `/* #[test] */` do not match (`negative/skipped_tests_comment_lookalikes.rs`).
- A test name (second argument) or a suite name (first argument) that starts with `DISABLED_` is a skipped test, as
  Google Test runs neither (`positive/tests/skipped_tests_disabled_suite.cpp`); a test with both is one finding.
- sueve's `SUEVE_TEST` and `SUEVE_TEST_F` are read as Google Test macros (`positive/tests/skipped_tests_disabled_sueve_test.cpp`),
  and rstest's `#[rstest]` as a test attribute (`positive/skipped_tests_ignored_rstest.rs`). A commented-out
  `// SUEVE_TEST(` or `// #[rstest]` is not a skipped test (`negative/tests/skipped_tests_comment_lookalikes.cpp`,
  `negative/skipped_tests_comment_lookalikes.rs`), and `SUEVE_SKIP()` is not a skip as `GTEST_SKIP()` is.

## Catch2 `[.]` / `[!hide]` tags and `doctest::skip()`

`TEST_CASE("name", "[.]") { ... }` parses as an `expression_statement` with a `MISSING ";"` followed by a bare
`compound_statement`; Pierzu accepts that MISSING `;` for known test macros, so these fixtures
parse. `positive/tests/skipped_tests_catch2_hidden_tag.cpp` covers `[.]`, `[!hide]` and `[!HIDE]` (tags compared
case-insensitively, as Catch2 does); `positive/tests/skipped_tests_doctest_skip.cpp` covers `doctest::skip()`;
`negative/tests/skipped_tests_catch2_doctest_running.cpp` has a non-hiding tag (`[fast]`), no tag, and no skip.
Not covered (no rule): other dot tags such as `[.slow]`, and `doctest::skip(false)`.

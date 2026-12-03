# Tests without assertions — fixtures

Presence rule, PerFile, **runs on test code only**. Rust (`.rs`) and C++ (`.cpp`).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**.
- **File unit (C++)**: the **file name with extension**.
- **`line`**: the first attribute of the test function (Rust); the line of the test macro call, `TEST(...)` or
  `TEST_CASE(...)` (C++). A `pierzu-ignore` comment directly above the test then applies to the finding.
- All C++ fixtures live in a `tests/` folder, so the whole file is test code.
- Each C++ fixture defines the test and assertion macros it uses, so it compiles with MSVC
  (`cl /std:c++latest /EHsc /c`) without a test framework.

## Choices where the counting rules are silent (conservative: fewer findings)

- `.unwrap_err()` and `.expect_err(..)` panic like `.unwrap()` and count as assertions.
- A call of a function or method defined anywhere counts when its name starts with `assert`, or with the word
  `check`, `expect` or `verify` (snake_case or CamelCase: `expect_sum`, `CheckSum`; not `expected_sum`, `checkout`)
  (`edge/tests_without_assertions_edge_rust_cases.rs`, `edge/tests/tests_without_assertions_edge_cpp_cases.cpp`,
  `negative/tests/tests_without_assertions_cpp_assertions.cpp`).
- C++ calls that end the program (`abort`, `exit`, `terminate`, `quick_exit`, `_Exit`) fail the test, as `panic!` does
  in Rust, and count as assertions.
- `SKIP(..)` (sueve, Catch2) and `SUEVE_SKIP(..)` skip a C++ test when it runs: such a test is not reported
  (`negative/tests/tests_without_assertions_cpp_not_reported.cpp`).
- A macro defined in the same file (`macro_rules!`, `#define`) whose text holds an assertion counts as a helper
  (`negative/tests_without_assertions_rust_assertions.rs`, `edge/tests/tests_without_assertions_edge_cpp_cases.cpp`).
- Code in a Rust macro call is read as tokens: `println!("{}", x.unwrap())` has an assertion.
- A helper is found by its name alone: a call of any function, method or macro with the name of an asserting helper
  of the file counts.
- A test whose body has code the parser cannot read is not reported.
- A helper that asserts through other helpers of the same file counts, at any depth: the rule said one level, but test
  files often check through a chain of helpers (`edge/tests_without_assertions_edge_rust_cases.rs`).

## Cases the rule decides

- `report_failure` and `FailureBuilder(..)` count as assertions, and a test that calls `report_skip` or `SkipBuilder(..)`
  is skipped: sueve's own tests fail and skip with them (user decision). They match by the last name, with any scope
  (`sueve::report_failure`, also a method of that name); only the call form, not `SkipBuilder{..}` or a named object
  (`negative/tests/tests_without_assertions_cpp_sueve_reports.cpp`).
- `SUCCEED()`, `GTEST_SUCCEED()` and `SUEVE_SUCCEED()` count as assertions: the test says on purpose that it passes
  when it runs to its end (`negative/tests/tests_without_assertions_cpp_succeed.cpp`).
- An assertion in a nested function or in a method of a local class does not count for the test around it.
- A skipped test (`#[ignore]`, `DISABLED_`, `GTEST_SKIP()`, a hidden Catch2 tag, `doctest::skip()`) and a test with an
  empty body are not reported (`negative/`).

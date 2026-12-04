# Changelog

This file lists the changes that you can see when you use Pierzu. The newest version is first.

## Unreleased

### Text report

- The text report groups the findings by file. The file and its health come first. Under it, each finding has a row
  (line, severity, metric, function) and its message on the next line. With `--changed-since`, `(new)` or `(was 12)`
  follows the function, and a change that a person must look at is a `review` row under its file, with its kind.
- The summary has one named row for each value: `health`, `findings`, `files`, `measured`, `export macros` and
  `pierzu.toml`. With `--changed-since`: `compared with`, `new or worse`, `information`, `review` and `not compared`.
- In a terminal, the report has colour. New option `--color auto|always|never`. The default `auto` obeys `NO_COLOR` and
  `CLICOLOR_FORCE`, and writes no colour to a file or a pipe. The JSON and SARIF reports do not change.
- A script that reads the text report must change. Use `--format json` in scripts: its shape does not change.

### Metrics

- C++ `unsafe_code`: a `// SAFETY:` comment directly above the statement that holds a `reinterpret_cast`, a
  `const_cast` or a C-style cast makes the finding `Info`, not `Warning`, as in Rust. See
  [Metrics](docs/metrics.md#unsafe_code).

## 0.2.0 (2026-12-03)

Pierzu 0.2.0 checks a change, not only a whole project. Read [Checking a change](docs/checking-a-change.md) first.

### Check a change

- New option `--changed-since <REFERENCE>`. Pierzu compares the working tree with the last commit in common with a
  branch, a tag or a full commit id. It reports only the findings that the change makes new or worse.

  ```sh
  pierzu check . --changed-since main
  ```

- The exit code is `1` when the change adds or makes worse a `Warning` or an `Error` finding.
- The exit code is `3` when a person must look at the change. These changes need a person: a new `pierzu-ignore`
  comment, a lint that is switched off once more, a skipped or removed test, a changed `pierzu.toml`, code that is no
  longer analyzed, and production code with findings that becomes test code.
- A test that the change makes weaker also needs a person: a test with fewer assertions, or a changed value in an
  assertion when the change also changes production code. Pierzu counts fewer assertions only in a test whose own code
  changes, white space and comments aside. A test that loses an assertion through a changed helper does not need a person.
- A change in only the comments or the layout of `pierzu.toml` does not need a person.
- A change that edits `pierzu.toml` must leave it valid, or the exit code is `2`. A change that corrects or deletes
  the `pierzu.toml` of the commit in common is compared with the default settings, and a person must look at it.
- Pierzu does not compare files in Git LFS. The report gives their number.
- Unreadable code in test files does not fail the change check.
- `--changed-since` runs `git`. Use it only in repositories that you trust.

### Baseline and ratchet removed

- The baseline file and the ratchet are removed. Every run reads the code and reports all findings. To stop new
  problems, use `--changed-since`.

### New options for the whole project

- `--min-health <SCORE>`: the exit code is `1` when the health is below the score.
- `--min-coverage <PERCENT>`: the exit code is `1` when Pierzu measured less than this share of the code lines.
- With `--changed-since`, both options use the whole project after the change.

### Reports

- The text report has a new line: `measured 96.4% of the code lines (12 of 331 not read)`. It also tells what
  `pierzu.toml` switches off, allows in some files or ignores.
- Each finding has a hint that tells one way to fix it. The JSON report gives it in `hint`. With `--changed-since`, the
  text report shows it under the finding.
- New format `--format sarif` for GitHub code scanning.
- The text report has a new line for the C++ export macros that Pierzu found by itself, for example
  `export macros found: MYLIB_API`. The JSON report gives them in `export_macros`.
- New: the `/pierzu-analyzer` skill for Claude Code, and a Stop hook that checks each change. See
  [Using Pierzu with Claude Code](docs/using-with-claude-code.md).

### Safety limits

- Pierzu does not analyze a file that is larger than 10 MB, that is nested more than 1,000 levels deep, or that takes
  more than 10 seconds to parse. The warning names the file and the limit, for example
  `src/tables.cpp: larger than 10 MB, not analyzed`. The other files are analyzed. The lines of the file count as not
  measured.
- With `--changed-since`, Pierzu does not compare such a file. The report names it, for example
  `src/tables.cpp: larger than 10 MB, not compared`. When a change makes a file go over a limit, a person must look
  (exit code `3`).
- Code nested deep in a Rust type (for example many `&` or `a::` in a row) no longer crashes Pierzu.

### New metrics

The new metrics have the severity `Info`. Thus they do not change the health score.

- `fake_implementations`: a function that ignores its parameters and returns a constant. A C++ member function that is
  defined outside its class is reported when Pierzu finds the class.
- `tests_without_assertions`: a test that has code but no assertion. In C++, `SUCCEED()`, `GTEST_SUCCEED()` and
  `SUEVE_SUCCEED()` count as an assertion, and so do the failure calls of sueve's own tests (`report_failure`).
- `reimplemented_helpers`: a new function that is almost a copy of a function that the project already has (75% or
  more). Pierzu compares the two functions with their local variables, parameters and type names renamed. Called
  functions, fields and enum values must be the same. Only a check with `--changed-since` gives this finding.

### Rule changes that change scores

Update your thresholds or your expectations after these changes:

- `cyclomatic_complexity`: a `match` or a `switch` counts one time, not one time for each arm or case. An `&&` or a
  `||` counts only in a condition. Most scores go up.
- `renamed_clones` has the severity `Info` instead of `Warning`. It does not cost points any more.
- `exact_clones`: the `const` and non-`const` overloads of a C++ function are not clones.
- `unsafe_code`: the C++ `const_cast` in a non-`const` overload that calls the `const` overload of the same name is not
  reported. A C++ `static_cast` to a floating-point type is not reported. A Rust `as` cast is reported only to an
  integer type of 32 bits or less. Rust `unsafe` code with a `// SAFETY:` comment directly above it has the severity
  `Info` instead of `Warning`. For an `unsafe` block, the comment can also be directly above the statement, the tail
  expression or the `match` arm that holds the block, for example in an argument of a call or as the body of a
  closure. A Rust `unsafe fn` whose doc comment has a `# Safety` heading also has the severity `Info`.
- `swallowed_errors`: `let _ = x.expect_err(..)` and `let _ = x.unwrap_err()` are not reported. They stop the program
  when there is no error, so they check something.
- `lint_suppressions`: a `NOLINT` comment inside a multi-line `#define` is not counted.
- `skipped_tests`: each test of a Google Test suite that `DISABLED_` switches off is reported as skipped.
- A parse error no longer skips the whole file. Pierzu measures the code around it: the other functions, the code
  outside functions, the length of the file and of the function, the parameters and the readable statements of the
  function. Thus you can get more findings in a file with a parse error.
- New finding `unreadable_code` for a C++ preprocessor line that the parser joins with the code below it.
- Every metric reads the same tests as test code: also `#[rstest]` functions in Rust, and sueve test macros
  (`SUEVE_TEST(...)`, ...) in C++. A sueve test whose name starts with `DISABLED_` is reported by `skipped_tests`.

### Reading C++

Pierzu reads more valid C++ code. Each of these was a parse error before:

- export macros that you list in `ignored_macros` in `pierzu.toml`, for example `MYLIB_API`;
- export macros that the project defines, for example `#define MYLIB_API __declspec(dllexport)`. Pierzu finds them by
  itself. You do not list them in `ignored_macros`. A macro defined as a standard attribute or a calling convention
  is also found, for example `#define MYLIB_NO_UNIQUE_ADDRESS [[no_unique_address]]` and `#define MYLIB_CALL __cdecl`;
- the Windows and Vulkan calling conventions, for example `WINAPI`, `CALLBACK` and `VKAPI_CALL`, in every project;
- default arguments in braces (`= {}`) and deleted functions;
- functions that return an array;
- pointers to members;
- small standard forms, for example bit-fields with a value and operators called by name;
- an attribute on an enum or before `friend`, and the `extern "C"` guard of a C header;
- an explicit instantiation declaration with `extern`;
- a pack expansion of values in braces;
- a declaration or a type as the argument of a macro;
- a namespace opened in two preprocessor branches and closed one time;
- an enum whose values come from a list macro, and a list macro of `case` labels;
- a cast to the type of a `decltype`;
- a macro call without a semicolon at file or namespace scope;
- a block comment inside a multi-line `#define`, and an `#undef` line between the values of an enum.

### Reading Rust

- An `unsafe extern` block with `safe` and `unsafe` declarations is no longer a parse error.

### JSON report versions

The JSON report of 0.1.1 has version `7`. 0.2.0 has version `14`:

| Version | Change |
|---|---|
| 8 | The baseline and ratchet fields are removed. |
| 9 | New: the report of `--changed-since`, with `comparison`, `findings[].status`, `findings[].base_value` and `needs_human`. |
| 10 | New: `hint` in each finding. |
| 11 | New: `measured` and `configuration`; `code_lines` and `measured_lines` in each file. |
| 12 | New: `comparison.files_in_git_lfs`. |
| 13 | New: `summary.export_macros`, and `export_macros` in the report of `--changed-since`. |
| 14 | New: `skipped` in the report of `--changed-since`, for files over a safety limit. |

## 0.1.1

The first version. Pierzu analyzes a Rust or C++ project and gives findings and a health score.

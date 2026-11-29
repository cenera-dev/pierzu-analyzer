# File length — fixtures

Defaults: warn ≥ 500, error ≥ 1000 LOC, test code excluded. Rust (`.rs`) and C++ (`.cpp`, `.h`).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/file_length_warn_exact.rs` → `file_length_warn_exact`).
- **File unit (C++)**: C++ unit names have no file part, so the file unit is the **file name with
  extension** (`file_length_warn_exact.cpp`); this keeps `x.h` and `x.cpp` apart.
- **`line`**: always 1 for a file-level finding. **`file`**: relative to this folder, `/` separators.
- **Test code**: a whole `#[cfg(test)]` / `#[test]` item, attribute line included, and a whole Google Test
  `TEST(...) { }` definition. Any path component `tests/` marks a test file (`negative/tests/...`), and so does
  a C++ file named `*_test.*`.
- **Generated code**: `@generated` in the first 5 lines → the file is skipped.

## Size of the files

File-length fixtures must exceed 500 lines, so they break the "< 40 lines" rule on purpose. They are generated
compactly: one constant per line (`pub const C0001: u32 = 1;` / `const int c0001 = 1;`) after a 2–3 line
comment header, so LOC = total lines − header (and − the blank/comment lines in the edge files).

## Hand counts

| File | LOC |
|---|---|
| `file_length_warn_exact` (.rs/.cpp) | 500 constants |
| `file_length_warn_between` (.rs/.cpp) | 750 constants |
| `file_length_error_exact` (.rs/.h) | 1000 constants |
| `file_length_below_warn` (.rs/.cpp) | 499 → no finding |
| `file_length_generated_skipped`, `tests/file_length_file_under_tests_dir`, `file_length_excluded_by_name_test.cpp` | 600, skipped / test code → no finding |
| `file_length_edge_test_mod.rs` | 500 + the `#[cfg(test)] mod tests` block (lines 504–528, 24 LOC) not counted |
| `file_length_edge_test_fn_outside_mod.rs` | 500 + three top-level `#[test]` fns (12 LOC) not counted |
| `file_length_edge_test_macro.cpp` | 500 + five `TEST(...)` bodies (15 LOC) not counted |
| `file_length_edge_preprocessor_lines_count.h` | 490 constants + 10 preprocessor lines |
| `file_length_edge_comments_and_blanks_excluded` (.rs/.cpp) | 500 constants among blank, `//`, `///`, `//!`, `/* */` lines; 6 code lines carry a trailing comment and count |

# Lint suppressions — fixtures

Presence rule, PerFile, also counts in test code. Rust (`.rs`) and C++ (`.cpp`, `.h`).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/lint_suppressions_allow_dead_code.rs` → `lint_suppressions_allow_dead_code`). Exception: a crate root is `src/lib.rs` or
  `src/main.rs` of a crate with a `Cargo.toml`, as everywhere else, with unit `crate`
  (`positive/lint_suppressions_crate_root_lib/src/lib.rs`).
- **File unit (C++)**: the **file name with extension** (`lint_suppressions_nolint.cpp`); C++ unit names have no file part.
- **`line`**: the line of the attribute, `#pragma` or comment. All attributes here fit on one line.
- **One finding per lint/warning/check listed**, so `expected.json` holds identical entries more than once
  (e.g. two Warnings on line 3 of `lint_suppressions_allow_multiple_lints.rs`); compare as a multiset.
- **`file`**: relative to this folder, `/` separators.
- **Test code is counted**: `positive/lint_suppressions_in_test_code.rs` (`#[cfg(test)]`) and `positive/lint_suppressions_in_test_code.cpp`
  (`TEST(...)` body).
- Header comments of C++ files never contain the no-lint marker itself, so they make no findings.

## Choices where the counting rules are silent (conservative: fewer findings)

- Only an attribute whose path is exactly `allow` / `expect` counts; `#[my_tool::allow(...)]` does not.
- Attributes inside macro token trees (`macro_rules!` bodies, invocations) are not seen (macros are opaque).
- `// NOLINTEND` is not listed by the counting rules and is not counted (`positive/lint_suppressions_nolintbegin.h`).
- `#pragma warning(push|pop|default: ...)`, `#pragma GCC diagnostic push|pop|warning|error` and `#pragma once`
  are not suppressions (`negative/lint_suppressions_pragma_not_suppressing.cpp`).
- Inner `#![allow]` in a file that is not a crate root keeps the normal severity
  (`positive/lint_suppressions_inner_allow_non_root.rs`); an outer `#[allow]` in `main.rs` too.

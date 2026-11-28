# EH-02 Lint suppressions — fixtures

Presence rule, PerFile, also counts in test code. Rust (`.rs`) and C++ (`.cpp`, `.h`, spec C4).

## Conventions

- **File unit (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/eh02_allow_dead_code.rs` → `eh02_allow_dead_code`). Exception: a crate root is `src/lib.rs` or
  `src/main.rs` of a crate with a `Cargo.toml`, as everywhere else, with unit `crate` (spec §1.2)
  (`positive/eh02_crate_root_lib/src/lib.rs`).
- **File unit (C++)**: the **file name with extension** (`eh02_nolint.cpp`); C++ unit names have no file part.
- **`line`**: the line of the attribute, `#pragma` or comment. All attributes here fit on one line.
- **One finding per lint/warning/check listed**, so `expected.json` holds identical entries more than once
  (e.g. two Warnings on line 3 of `eh02_allow_multiple_lints.rs`); compare as a multiset.
- **`file`**: relative to this folder, `/` separators.
- **Test code is counted**: `positive/eh02_in_test_code.rs` (`#[cfg(test)]`) and `positive/eh02_in_test_code.cpp`
  (`TEST(...)` body).
- Header comments of C++ files never contain the no-lint marker itself, so they make no findings.

## Choices where the spec is silent (conservative: fewer findings)

- Only an attribute whose path is exactly `allow` / `expect` counts; `#[my_tool::allow(...)]` does not.
- Attributes inside macro token trees (`macro_rules!` bodies, invocations) are not seen (macros are opaque).
- `// NOLINTEND` is not listed by the spec and is not counted (`positive/eh02_nolintbegin.h`).
- `#pragma warning(push|pop|default: ...)`, `#pragma GCC diagnostic push|pop|warning|error` and `#pragma once`
  are not suppressions (`negative/eh02_pragma_not_suppressing.cpp`).
- Inner `#![allow]` in a file that is not a crate root keeps the normal severity
  (`positive/eh02_inner_allow_non_root.rs`); an outer `#[allow]` in `main.rs` too.

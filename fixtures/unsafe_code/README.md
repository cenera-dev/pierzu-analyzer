# Unsafe and type escapes — fixtures

Presence rule (value 1 per match). Rust (`.rs`) and C++ (`.cpp`, `.h`).

## Conventions

- **Unit names (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/unsafe_code_unsafe_block.rs` → `unsafe_code_unsafe_block::read_raw`), then impl type and fn name.
- **Unit names (C++)**: namespaces + classes, no file path: `geo::Rect::area`, `narrow`.
- **Matches outside any function** (Rust `unsafe impl`) belong to the **file unit**, which for Rust is the
  module path (`unsafe_code_unsafe_impl`).
- **`line`**: the first line of the matched node: the `unsafe` keyword of an `unsafe_block`, the start of the
  `function_item` for `unsafe fn` (no attributes in these fixtures), the call for `transmute`, the cast expression.
- **`file`**: relative to this folder, `/` separators.
- **Test code** (`#[cfg(test)]`, `#[test]`, `TEST(...) { }`) is excluded: `negative/unsafe_code_test_code_excluded.rs`,
  `negative/unsafe_code_test_macro_excluded.cpp`.

## Choices where the counting rules are silent (conservative: fewer findings)

- `unsafe trait` declarations are not reported (the rule lists only blocks, `unsafe fn`, `unsafe impl`).
- `as char` and `as <type alias>` are not numeric-primitive casts.
- `dynamic_cast` is not reported; `static_cast` only to `int` / `float` / `double` is used for Info, so the
  fixtures don't depend on whether `long`, `unsigned`, `char` or `size_t` are "numeric primitives".
- An `unsafe fn` that also contains an `unsafe` block gives two Warnings (`edge/unsafe_code_edge_unsafe_fn_with_block.rs`).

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

## Rules decided with the user

- A Rust `as` cast is reported only to `u8`, `u16`, `u32`, `i8`, `i16` and `i32`; casts to `u64`, `i64`, `u128`,
  `i128`, `usize` and `isize` are not (`negative/unsafe_code_cast_wide_integer.rs`, including a narrowing
  `u128 as u64`).
- A Rust `unsafe` block, `unsafe fn` or `unsafe impl` with a `// SAFETY:` (or `/* SAFETY:`) comment directly above
  it on its own line, with only attributes or other comments between and no blank line, is Info; for a block also
  as its first line inside, or above the `let` or expression statement, the tail expression or the match arm whose
  expression holds the block: as its value, in an argument, as the receiver of a method call, or as the whole body of
  a closure (also in braces or parentheses). A doc comment, a comment at the end of a line of code, a blank line, a
  statement between, a comment above the function, a comment above a `match`, an `if`, a loop or a `let ... else` for
  the blocks in its arms, branches or body, or a comment above a statement for a block in a closure with more in its
  body keeps the Warning (`positive/unsafe_code_safety_comment.rs`,
  `positive/unsafe_code_safety_comment_in_statement.rs`). clippy's `undocumented_unsafe_blocks` agrees on each case of
  that file. clippy also accepts a comment on the line directly above the `unsafe` keyword in a few more places (a
  one-line `if` or `let ... else`, a comment inside a statement above an argument that holds the block deeper down); there Pierzu keeps the Warning.
- A Rust `unsafe fn` whose outer doc comment (`///`, `/** */` or `#[doc = "..."]`) has a Markdown heading named `Safety`,
  of any level (`# Safety`, `## Safety`), is Info. Without it the `unsafe fn` stays a Warning; the heading does not count
  for an `unsafe` block (also one inside that function) or an `unsafe impl` (`positive/unsafe_code_safety_section.rs`).

## Choices where the counting rules are silent (conservative: fewer findings)

- `unsafe trait` declarations are not reported (the rule lists only blocks, `unsafe fn`, `unsafe impl`).
- An `unsafe extern` block and its `safe` and `unsafe` declarations are not reported: they have no body
  (`negative/unsafe_code_extern_block_declarations.rs`). That such a block parses without errors is tested in
  `crates/pierzu-cli/tests/repositories/around_parse_errors.rs`.
- `as char` and `as <type alias>` are not integer-primitive casts. `as f32` and `as f64` are not reported
  (`negative/unsafe_code_cast_floating_point.rs`).
- `dynamic_cast` is not reported; `static_cast` only to `int` is used for Info, so the fixtures don't depend on
  whether `long`, `unsigned`, `char` or `size_t` are "numeric primitives". A `static_cast` to `float`, `double` or
  `long double` is not reported (`negative/unsafe_code_static_cast_floating_point.cpp`).
- A `const_cast` in a non-const member function whose operand calls the member of the same name on
  `static_cast<const X&>(*this)` or `std::as_const(*this)` (also unqualified `as_const`, also `X const&`; `[]` in
  `operator[]`) is not reported: the non-const overload that calls the const one, also defined outside the class
  (`negative/unsafe_code_const_cast_to_const_overload.cpp`). Other operands, other names, `const` functions and
  lambdas (where `*this` can be a copy the lambda holds) stay Warnings
  (`positive/unsafe_code_const_cast_other_operands.cpp`).
- An `unsafe fn` that also contains an `unsafe` block gives two Warnings (`edge/unsafe_code_edge_unsafe_fn_with_block.rs`).

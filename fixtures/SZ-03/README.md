# SZ-03 Parameter count — fixtures

Defaults: warn ≥ 5, error ≥ 7. Rust (`.rs`) and C++ (`.cpp`, `.h`).

## Conventions

- **Unit names (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/sz03_warn_exact.rs` → `sz03_warn_exact::five`), then spec §1.2
  (`sz03_trait_impl_method::<Point as Handler>::handle`, generics dropped: `...::Store::put`).
- **Unit names (C++)**: spec C1 (namespaces + classes, no file path): `geo::Rect::scale`, `Rect::Rect`.
- **`line`**: the line of the function's **name** (`sz03_error_above.rs` has its parameters on later lines).
- **`file`**: relative to this folder, `/` separators.
- **Test code**: `#[cfg(test)]` items, files with a `tests/` path component.

## Counting notes

- Rust `self: Box<Self>` parses as a `parameter` whose pattern is `self`, not as a `self_parameter`;
  the spec says it does not count (`sz03_edge_self_not_counted.rs`).
- C++ C-style `...` is an anonymous `"..."` token in the `parameter_list`, not a named node; it counts 1
  (`sz03_edge_variadic.cpp`).
- C++ parameter packs (`Ts... args`, `variadic_parameter_declaration`) are not covered: the spec lists only
  `parameter_declaration`, `optional_parameter_declaration` and "a variadic `...`".

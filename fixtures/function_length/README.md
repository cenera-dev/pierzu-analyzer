# Function length — fixtures

Defaults: warn ≥ 50, error ≥ 100 LOC. Rust (`.rs`) and C++ (`.cpp`, `.h`).

## Conventions

- **Unit names (Rust)**: fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/function_length_warn_exact.rs` → `function_length_warn_exact`), then the impl type and fn name (`function_length_method_in_impl::Parser::parse`).
- **Unit names (C++)**: namespaces + classes, no file path: `geo::Rect::twice`, `Parser::parse`.
- **`line`**: the line of the function's **name**, not the first attribute / `template` line, so Rust and C++ agree.
- **`file`**: relative to this folder, `/` separators.
- **Test code**: a `#[test]` / `#[cfg(test)]` item and a Google Test `TEST(...) { }` definition are test code
  as a whole, attribute line included.

## Size of the files

A function-length fixture must exceed 50 lines, so these files break the "< 40 lines" rule on purpose. They
are generated compactly: one `total += N;` statement per line, so the LOC is easy to count by line numbers.

## Hand counts

| File | Counted range | LOC |
|---|---|---|
| `function_length_warn_exact` (.rs/.cpp) | `fn`/`int` line 3 … `}` line 52 | 50 |
| `function_length_warn_between.rs` | 3 … 77 | 75 |
| `function_length_error_exact` (.rs/.cpp) | 3 … 102 | 100 |
| `function_length_method_in_impl.rs` | 6 … 65 | 60 |
| `function_length_method_in_class.h` | 5 … 79 | 75 |
| `function_length_out_of_class_method.cpp` | 5 … 64 | 60 |
| `function_length_below_warn` (.rs/.cpp) | 2 … 50 | 49 → no finding |
| `function_length_edge_attributes_count.rs` | 2 attribute lines + 48 | 50 |
| `function_length_edge_doc_comments_excluded.rs` | 7 … 56 (4 doc lines above not counted) | 50 |
| `function_length_edge_comments_and_blanks_excluded` | 65 lines, 15 of them blank or comment | 50 |
| `function_length_edge_nested_fn_excluded.rs` | `outer` 3 … 82 minus `helper` 5 … 34 (30 LOC, below warn) | 50 |
| `function_length_edge_closure_counts.rs` / `function_length_edge_lambda_counts.cpp` | 3 … 52, closure included | 50 |
| `function_length_edge_macro_lines_count.rs` | 3 … 52, `vec![...]` lines included | 50 |
| `function_length_edge_template_line_counts.cpp` | `template` line 3 … `}` 52 | 50 |
| `function_length_edge_attribute_counts.cpp` | `[[nodiscard]]` line 3 … `}` 52 | 50 |

The negative test-code files hold 60-LOC functions that would be a Warning if test code were measured.

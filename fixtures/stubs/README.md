# Stubs and placeholders: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/stubs_marker_comments.rs` -> `stubs_marker_comments`), then inline `mod`s, impl type and fn name (`stubs_marker_comments::Cache::evict`).
- **File unit:** a marker comment outside every function belongs to the file unit, named by the module path alone
  (`stubs_comment_outside_function`).
- **C++ unit names:** namespaces and classes only, never the file path (`cache::Cache::evict`).
  No C++ fixture has a marker comment outside a function, because no rule names the C++ file unit.
- **`line`**: the line of the macro invocation, of the comment (all comments here are one line), or of the
  `throw` statement.
- **`value`** is 1 (presence rule). Macros and stub `throw`s are Error, comments are Info.
- The comment at the top of each file explains the expectation. Those header comments never contain the four
  marker words as whole upper-case words, so they produce no findings themselves.

## Coverage

| Rule | Positive | Negative |
|---|---|---|
| `todo!` / `unimplemented!` | `stubs_todo_macro`, `stubs_unimplemented_macro`, `stubs_todo_inside_closure` | `stubs_negative_not_in_a_comment` (a fn named `todo`), `edge/stubs_edge_unreachable` |
| Marker comments | `stubs_marker_comments.rs/.cpp`, `stubs_comment_outside_function` | `stubs_negative_case_and_word_boundary.rs/.cpp`, `stubs_negative_not_in_a_comment` (strings, identifiers) |
| C++ stub `throw` | `stubs_throw_not_implemented`, `stubs_throw_unimplemented_any_case`, `stubs_throw_nested_string_literal` | `stubs_negative_throw_other_message`, the string outside a `throw` in `stubs_negative_case_and_word_boundary.cpp` |
| Test code excluded | | `stubs_negative_in_test_code.rs`, `stubs_negative_in_gtest_body.cpp` |

## Readings of the counting rules and open decisions (conservative where open)

- Marker comments in test code are NOT reported. The "non-test code" rule names only the macros, but
  test code is excluded from every metric unless the metric says otherwise.
- "Contains a string literal" includes a literal nested inside the thrown expression
  (`throw std::logic_error(name + std::string(": not implemented yet"))`).
- A `throw` of a type named like a stub (`throw NotImplementedError{}`) with no matching literal is not reported.

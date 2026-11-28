# IN-01 Stubs and placeholders: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/in01_marker_comments.rs` -> `in01_marker_comments`), then inline `mod`s, impl type and fn name as in
  spec §1.2 (`in01_marker_comments::Cache::evict`).
- **File unit:** a marker comment outside every function belongs to the file unit, named by the module path alone
  (`in01_comment_outside_function`).
- **C++ unit names:** as spec C1: namespaces and classes only, never the file path (`cache::Cache::evict`).
  No C++ fixture has a marker comment outside a function, because C1 does not name the C++ file unit.
- **`line`**: the line of the macro invocation, of the comment (all comments here are one line), or of the
  `throw` statement.
- **`value`** is 1 (presence rule). Macros and stub `throw`s are Error, comments are Info.
- The comment at the top of each file explains the expectation. Those header comments never contain the four
  marker words as whole upper-case words, so they produce no findings themselves.

## Coverage

| Rule | Positive | Negative |
|---|---|---|
| `todo!` / `unimplemented!` | `in01_todo_macro`, `in01_unimplemented_macro`, `in01_todo_inside_closure` | `in01_negative_not_in_a_comment` (a fn named `todo`), `edge/in01_edge_unreachable` |
| Marker comments | `in01_marker_comments.rs/.cpp`, `in01_comment_outside_function` | `in01_negative_case_and_word_boundary.rs/.cpp`, `in01_negative_not_in_a_comment` (strings, identifiers) |
| C++ stub `throw` | `in01_throw_not_implemented`, `in01_throw_unimplemented_any_case`, `in01_throw_nested_string_literal` | `in01_negative_throw_other_message`, the string outside a `throw` in `in01_negative_case_and_word_boundary.cpp` |
| Test code excluded | | `in01_negative_in_test_code.rs`, `in01_negative_in_gtest_body.cpp` |

## Spec readings and open decisions (conservative where open)

- Marker comments in test code are NOT reported. IN-01 says "non-test code" only for the macros, but §1.4 excludes
  test code from every metric unless the metric says otherwise.
- "Contains a string literal" includes a literal nested inside the thrown expression
  (`throw std::logic_error(name + std::string(": not implemented yet"))`).
- A `throw` of a type named like a stub (`throw NotImplementedError{}`) with no matching literal is not reported.

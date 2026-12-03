# Swallowed errors: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/swallowed_errors_if_let_err_empty.rs` -> `swallowed_errors_if_let_err_empty`), then inline `mod`s, impl type and fn name
  (`swallowed_errors_if_let_err_empty::net::send_ping`, `swallowed_errors_match_err_rest_unit::<Store as Drop>::drop`).
- **C++ unit names:** namespaces and classes only, never the file path (`io::File::close`).
- **`line`**: the line where the matched node starts: the `let` statement, the expression statement, the
  `match_arm`, the `if` expression, the `catch_clause` (its `catch` keyword), the `(void)` cast statement.
- **`value`** is 1 (presence rule).
- The comment at the top of each file explains the expectation.
- No fixture uses the `ignore_calls` config; it needs a `pierzu.toml` and belongs to a config test.

## Coverage

| Rule | Positive | Negative |
|---|---|---|
| `let _ = <call / method call / try>` | `swallowed_errors_let_underscore_call`, `_method_call`, `_try`, `swallowed_errors_two_identical_discards`, `swallowed_errors_discard_inside_closure`, `swallowed_errors_let_underscore_function_named_unwrap_err` | `swallowed_errors_negative_let_underscore_not_a_call`, `swallowed_errors_negative_expected_error`, `edge/swallowed_errors_edge_write_macro`, `edge/swallowed_errors_edge_named_underscore` |
| `.ok();` statement | `swallowed_errors_discarded_ok` | `swallowed_errors_negative_ok_value_used` |
| `Err(_)` / `Err(..)` arm with `{}` / `()` | `swallowed_errors_match_err_wildcard_empty_block`, `swallowed_errors_match_err_rest_unit` | `swallowed_errors_negative_err_arm_handled` |
| `if let Err(_) = .. {}` | `swallowed_errors_if_let_err_empty` | `swallowed_errors_negative_if_let_err_handled` |
| C++ empty `catch` | `swallowed_errors_catch_all_empty`, `swallowed_errors_catch_typed_empty`, `swallowed_errors_catch_in_lambda` | `swallowed_errors_negative_catch_handled` |
| C++ `(void)call(...)` (Info) | `swallowed_errors_void_cast_call` | `swallowed_errors_negative_void_cast_not_a_call` |
| C++ ignored macros (`ignored_macros.json`) | `swallowed_errors_void_cast_next_to_an_ignored_macro` |  |
| Test code excluded | | `swallowed_errors_negative_in_test_code.rs`, `swallowed_errors_negative_in_gtest_body.cpp` |

## Readings of the counting rules and open decisions (conservative where open)

- A comment-only body (`Err(_) => { /* .. */ }`, `catch (...) { // .. }`) is NOT empty: not reported
  (`edge/swallowed_errors_edge_err_arm_comment_only.rs`, `edge/swallowed_errors_edge_catch_comment_only.cpp`).
- `static_cast<void>(call())` is not the `(void)call(...)` form: not reported (`edge/swallowed_errors_edge_static_cast_void.cpp`).
- `let _ = result;` (a plain identifier holding a Result) is not reported: the rule names only calls,
  method calls and `?`.

## Rules decided with the user

- `let _ =` of a method call ending in `.expect_err(..)` or `.unwrap_err()` is not reported: it panics when there
  is no error (`negative/swallowed_errors_negative_expected_error.rs`). A function of that name is a call like any
  other (`positive/swallowed_errors_let_underscore_function_named_unwrap_err.rs`). The rule reads only the method
  name: a project's own `unwrap_err` method that returns a `Result` is skipped too. The path form
  `Result::unwrap_err(r)` and `let _ = r.unwrap_err()?;` are still reported (the rule names the method call only).

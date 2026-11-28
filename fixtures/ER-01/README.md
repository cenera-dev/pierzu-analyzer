# ER-01 Swallowed errors: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/er01_if_let_err_empty.rs` -> `er01_if_let_err_empty`), then inline `mod`s, impl type and fn name
  as in spec §1.2 (`er01_if_let_err_empty::net::send_ping`, `er01_match_err_rest_unit::<Store as Drop>::drop`).
- **C++ unit names:** as spec C1: namespaces and classes only, never the file path (`io::File::close`).
- **`line`**: the line where the matched node starts: the `let` statement, the expression statement, the
  `match_arm`, the `if` expression, the `catch_clause` (its `catch` keyword), the `(void)` cast statement.
- **`value`** is 1 (presence rule).
- The comment at the top of each file explains the expectation.
- No fixture uses the `ignore_calls` config; it needs a `pierzu.toml` and belongs to a config test.

## Coverage

| Rule | Positive | Negative |
|---|---|---|
| `let _ = <call / method call / try>` | `er01_let_underscore_call`, `_method_call`, `_try`, `er01_two_identical_discards`, `er01_discard_inside_closure` | `er01_negative_let_underscore_not_a_call`, `edge/er01_edge_write_macro`, `edge/er01_edge_named_underscore` |
| `.ok();` statement | `er01_discarded_ok` | `er01_negative_ok_value_used` |
| `Err(_)` / `Err(..)` arm with `{}` / `()` | `er01_match_err_wildcard_empty_block`, `er01_match_err_rest_unit` | `er01_negative_err_arm_handled` |
| `if let Err(_) = .. {}` | `er01_if_let_err_empty` | `er01_negative_if_let_err_handled` |
| C++ empty `catch` | `er01_catch_all_empty`, `er01_catch_typed_empty`, `er01_catch_in_lambda` | `er01_negative_catch_handled` |
| C++ `(void)call(...)` (Info) | `er01_void_cast_call` | `er01_negative_void_cast_not_a_call` |
| Test code excluded | | `er01_negative_in_test_code.rs`, `er01_negative_in_gtest_body.cpp` |

## Spec readings and open decisions (conservative where open)

- A comment-only body (`Err(_) => { /* .. */ }`, `catch (...) { // .. }`) is NOT empty: not reported
  (`edge/er01_edge_err_arm_comment_only.rs`, `edge/er01_edge_catch_comment_only.cpp`).
- `static_cast<void>(call())` is not the `(void)call(...)` form: not reported (`edge/er01_edge_static_cast_void.cpp`).
- `let _ = result;` (a plain identifier holding a Result) is not reported: the rule names only calls,
  method calls and `?`.

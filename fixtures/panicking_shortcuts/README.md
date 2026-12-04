# Panicking shortcuts: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/panicking_shortcuts_expect.rs` -> `panicking_shortcuts_expect`), then impl type and fn name
  (`panicking_shortcuts_expect::Config::port`, `panicking_shortcuts_panic_macro::<Level as Default>::default`).
- **C++ unit names:** namespaces and classes only, never the file path (`cfg::Loader::require`).
- **`line`**: the line of the matched call / macro invocation.
- **`value`** is 1 (presence rule). `.unwrap()` and `panic!` and the C++ calls are Warning; `.expect(..)` is Info.
- The comment at the top of each file explains the expectation.
- `allow_in` is not covered: it needs a `pierzu.toml` and belongs to a config test.

## Coverage

| Rule | Positive | Negative |
|---|---|---|
| `.unwrap()` | `panicking_shortcuts_unwrap`, `panicking_shortcuts_mixed_in_one_function` (incl. inside a closure) | `edge/panicking_shortcuts_edge_unwrap_or` |
| `.expect(..)` | `panicking_shortcuts_expect`, `panicking_shortcuts_mixed_in_one_function` | |
| `panic!` | `panicking_shortcuts_panic_macro`, `panicking_shortcuts_mixed_in_one_function` | `panicking_shortcuts_negative_unlisted_macros_and_methods` |
| `build.rs`, `const` / `static` initializers | | `negative/build.rs`, `panicking_shortcuts_negative_const_static_initializers` |
| C++ `abort` ... `_Exit` (9 names) | `panicking_shortcuts_abort`, `panicking_shortcuts_std_qualified_calls`, `panicking_shortcuts_unqualified_exit_family`, `panicking_shortcuts_abort_in_lambda` | |
| C++ `throw`, `.value()` | | `panicking_shortcuts_negative_throw_and_value` |
| Test code excluded | | `panicking_shortcuts_negative_in_test_code.rs`, `panicking_shortcuts_negative_in_rstest.rs`, `panicking_shortcuts_negative_in_test_macros.cpp`, `panicking_shortcuts_negative_in_sueve_tests.cpp` |

## Readings of the counting rules and open decisions (conservative where open)

- `build.rs` exclusion is read as "any file named `build.rs`", so `negative/build.rs` is excluded even though it
  is not at a crate root.
- Associated consts (`impl Limits { pub const MAX: u32 = ..unwrap(); }`) count as `const` initializers: excluded.
- Unlisted panicking methods/macros (`unwrap_err`, `expect_err`, `assert!`, `unreachable!`) are not reported.
- C++ member calls (`app.exit(0)`, `job->abort()`) and other namespaces (`ui::exit()`) are not the listed
  free functions: not reported (`edge/panicking_shortcuts_edge_member_or_other_namespace_exit.cpp`).

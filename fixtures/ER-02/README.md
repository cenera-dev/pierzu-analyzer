# ER-02 Panicking shortcuts: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/er02_expect.rs` -> `er02_expect`), then impl type and fn name as in spec §1.2
  (`er02_expect::Config::port`, `er02_panic_macro::<Level as Default>::default`).
- **C++ unit names:** as spec C1: namespaces and classes only, never the file path (`cfg::Loader::require`).
- **`line`**: the line of the matched call / macro invocation.
- **`value`** is 1 (presence rule). `.unwrap()` and `panic!` and the C++ calls are Warning; `.expect(..)` is Info.
- The comment at the top of each file explains the expectation.
- `allow_in` is not covered: it needs a `pierzu.toml` and belongs to a config test.

## Coverage

| Rule | Positive | Negative |
|---|---|---|
| `.unwrap()` | `er02_unwrap`, `er02_mixed_in_one_function` (incl. inside a closure) | `edge/er02_edge_unwrap_or` |
| `.expect(..)` | `er02_expect`, `er02_mixed_in_one_function` | |
| `panic!` | `er02_panic_macro`, `er02_mixed_in_one_function` | `er02_negative_unlisted_macros_and_methods` |
| `build.rs`, `const` / `static` initializers | | `negative/build.rs`, `er02_negative_const_static_initializers` |
| C++ `abort` ... `_Exit` (9 names) | `er02_abort`, `er02_std_qualified_calls`, `er02_unqualified_exit_family`, `er02_abort_in_lambda` | |
| C++ `throw`, `.value()` | | `er02_negative_throw_and_value` |
| Test code excluded | | `er02_negative_in_test_code.rs`, `er02_negative_in_test_macros.cpp` |

## Spec readings and open decisions (conservative where open)

- `build.rs` exclusion is read as "any file named `build.rs`", so `negative/build.rs` is excluded even though it
  is not at a crate root.
- Associated consts (`impl Limits { pub const MAX: u32 = ..unwrap(); }`) count as `const` initializers: excluded.
- Unlisted panicking methods/macros (`unwrap_err`, `expect_err`, `assert!`, `unreachable!`) are not reported.
- C++ member calls (`app.exit(0)`, `job->abort()`) and other namespaces (`ui::exit()`) are not the listed
  free functions: not reported (`edge/er02_edge_member_or_other_namespace_exit.cpp`).

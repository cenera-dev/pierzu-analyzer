# Fake implementations: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **Rust unit names:** the module path is the file stem, then the impl type and the function name
  (`fake_implementations_constant_results::Order::weight`).
- **C++ unit names:** namespaces and classes only, never the file path (`shop::tax`, `Cart::count`).
- **`line`**: the line of the function name. **`value`** is 1 (presence rule). Every finding is Info.
- Every C++ file compiles with MSVC (`cl /std:c++latest /EHsc /c`).

## Coverage

| Rule | Positive | Negative or edge |
|---|---|---|
| Rust constants: literals, `None`, `Ok(())`, `Ok(3)`, `Vec::new()`, `Vec::<u8>::new()`, `String::new()`, `Default::default()`, `String::default()`, `Report {}`, `return 3;` | `fake_implementations_constant_results.rs` | `edge/fake_implementations_edge_rust.rs` (`-1`, `Some(0)`, an empty body, a second statement) |
| C++ constants: literals, `true`, `false`, `nullptr`, `{}`, `Report{}`, `T{}` in a template | `fake_implementations_constant_results.cpp` | `edge/fake_implementations_edge_cpp.cpp` (`-1`, `Report()`) |
| A parameter that the body reads | | `negative/fake_implementations_negative_rust.rs`, `negative/fake_implementations_negative_cpp.cpp` |
| `self` / `this` do not count | `Order::weight`, `Cart::count` | `Order::len` |
| `_`, `_name`, an unnamed C++ parameter | `ratio` (Rust: `_total` left out, `parts` reported), `partly` (C++) | `default_weight`, `default_tax`, `count(int)` |
| Trait default and trait implementation | | `Priced::price`, `<Order as Priced>::price` |
| `virtual`, `override`, `final` | | `Shape`, `Square` |
| `const fn`, `constexpr`, `consteval` | | `max_items`, `min_items` |
| No parameters, `(void)` | | `default_port`, `answer`, `none` |
| Test code | | `#[cfg(test)]` helper, `negative/fake_implementations_negative_helpers_test.cpp` |

## Readings of the rule (the reading that reports less)

- A negative number (`-1`) is not a literal, in Rust and in C++.
- Rust `{}` is an empty struct expression (`T {}`), the same as C++ `T{}`. An empty function body is not reported.
- A destructured Rust parameter (`(x, y): (i32, i32)`) does not count.
- A C++ parameter with `[[maybe_unused]]`, before or after its name, does not count.
- Rust: an `extern` function, a function with `#[allow]` / `#[expect]` of an `unused` lint, and `default()` of a
  module (`config::default()`) are not reported.
- C++: a method of a class with a base class (it can override without `override`) and an explicit specialization
  (`template <>`) are not reported.
- A C++ function defined with its scope (`int Runner::score(int level)`) is reported only when the analyzed files hold
  exactly one definition with a body of the class (namespaces and enclosing classes included, `#if` branches counted
  apart), with no base class, that declares the member, with no `virtual`, `override` or `final` on any declaration of
  that name (`positive/fake_implementations_member_defined_outside.cpp` with its header,
  `positive/fake_implementations_member_defined_in_same_file.cpp`). Not reported: a class with a base class, an
  overload next to a `virtual` one, a `virtual` member, a class defined twice (`Clock`), a function of a namespace
  (`edge/fake_implementations_edge_member_defined_outside.cpp`), and any member when a file with the class name after
  `class` or `struct` on a line has code the parser cannot read.

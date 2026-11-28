# Metrics

This page lists every metric of Pierzu. For each metric, it shows what it measures, a small example that gives a
finding, and the default settings.

There are two kinds of metrics:

- A **value metric** measures a number (for example, the complexity of a function). It gives a `Warning` when the
  number is equal to or more than `warn`, and an `Error` when it is equal to or more than `error`. You can change
  `warn` and `error` in `pierzu.toml` (see [Configuration](configuration.md)).
- A **rule** finds a pattern (for example, `.unwrap()`). Each match is one finding with the value `1`. The severity
  is fixed for each pattern. A rule has no thresholds.

All metrics run on Rust and on C++. Unless the metric says otherwise, Pierzu does not measure test code. Test code
is:

- Rust: items under `#[cfg(test)]`, functions with `#[test]` (or another attribute that ends in `test`, for example
  `#[tokio::test]`), and files under `tests/`, `benches/` and `examples/`.
- C++: files under `tests/`, `test/`, `benches/`, `examples/`, files named `*_test.*`, `*_tests.*` or `test_*.*`, and
  the bodies of Google Test, Catch2, doctest and Boost.Test test macros (`TEST(...)`, `TEST_CASE(...)`, ...).

Pierzu does not expand macros. Code inside a Rust macro call (for example `println!(...)`) does not count for
complexity.

## Summary

| ID | Name | Kind | Default `warn` | Default `error` |
|---|---|---|---|---|
| [`CX-01`](#cx-01-cyclomatic-complexity) | Cyclomatic complexity | value, per function | 10 | 20 |
| [`CX-02`](#cx-02-cognitive-complexity) | Cognitive complexity | value, per function | 15 | 25 |
| [`CX-03`](#cx-03-nesting-depth) | Nesting depth | value, per function | 4 | 6 |
| [`SZ-01`](#sz-01-function-length) | Function length | value, per function | 50 | 100 |
| [`SZ-02`](#sz-02-file-length) | File length | value, per file | 500 | 1000 |
| [`SZ-03`](#sz-03-parameter-count) | Parameter count | value, per function | 5 | 7 |
| [`DU-01`](#du-01-exact-clones) | Exact clones | value, across files | 2 | (none) |
| [`DU-02`](#du-02-renamed-clones) | Renamed clones | value, across files | 2 | (none) |
| [`EH-01`](#eh-01-unsafe-code-and-type-escapes) | Unsafe code and type escapes | rule | | |
| [`EH-02`](#eh-02-lint-suppressions) | Lint suppressions | rule | | |
| [`EH-03`](#eh-03-skipped-tests) | Skipped tests | rule | | |
| [`ER-01`](#er-01-swallowed-errors) | Swallowed errors | rule | | |
| [`ER-02`](#er-02-panicking-shortcuts) | Panicking shortcuts | rule | | |
| [`IN-01`](#in-01-stubs-and-placeholders) | Stubs and placeholders | rule | | |
| [`CH-01.lines`](#ch-01-diff-size) | Diff size: changed lines | value, per change | 400 | 1000 |
| [`CH-01.files`](#ch-01-diff-size) | Diff size: changed files | value, per change | 15 | 40 |
| [`PZ-PARSE`](#pz-parse-parse-errors) | Parse errors | built in | | |
| [`PZ-SUPPRESS`](#pz-suppress-suppression-problems) | Suppression problems | built in | | |

In the examples, the line numbers are the lines in the example files.

---

## Complexity

### CX-01 Cyclomatic complexity

**What it measures:** the number of paths through a function. Each path needs its own test. The count starts at 1
and adds 1 for each decision.

**Example (Rust):**

```rust
pub fn shipping_cost(order: &Order) -> u32 {
    let mut cost = 0;
    for item in &order.items {                                          // +1
        if *item > 0 {                                                  // +1
            if order.express {                                          // +1
                if order.country == "ES" {                              // +1
                    if *item > 100 {                                    // +1
                        cost += 5;
                    } else if *item > 50 {                              // +1
                        cost += 7;
                    } else {
                        cost += 9;
                    }
                } else if order.country == "FR" || order.country == "DE" { // +1 +1 (||)
                    cost += 12;
                } else {
                    cost += 20;
                }
            } else if *item > 100 && order.country == "ES" {            // +1 +1 (&&)
                cost += 2;
            } else {
                cost += 4;
            }
        }
    }
    cost
}
```

```text
src/orders.rs:7: Warning CX-01 orders::shipping_cost: cyclomatic complexity 11 (threshold 10)
```

**What counts (+1 each):**

| Rust | C++ |
|---|---|
| `if`, `else if`, `if let` | `if`, `else if`, `if constexpr` |
| `while`, `while let`, `for` | `while`, `do`, `for`, range `for` |
| each `match` arm after the first one | each `case` with a value (not `default`) |
| a match guard (`x if x > 0 =>`) | `? :` |
| `let ... else` | each `catch` |
| each `&&` and `||` | each `&&`, `||`, `and`, `or` |

**What does not count:** `else`, `loop`, `?`, `return`, `break`, `continue`, `goto`, `throw`, macro calls, and
closures or lambdas themselves (the decisions inside them count for the function).

**Defaults:** `warn = 10`, `error = 20`. The finding points at the line of the function name.

### CX-02 Cognitive complexity

**What it measures:** how hard the function is to read. It follows the SonarSource Cognitive Complexity method.
A decision inside other decisions costs more than a decision at the top level.

**Example (C++):**

```cpp
int classify(int sides, int width, int height, bool filled) {
    int kind = 0;
    for (int i = 0; i < sides; ++i) {          // +1
        if (width > 0) {                       // +2 (nesting 1)
            if (height > 0) {                  // +3 (nesting 2)
                switch (sides) {               // +4 (nesting 3)
                case 3:
                    kind += filled ? 1 : 2;    // +5 (nesting 4)
                    break;
                case 4:
                    kind += width == height ? 3 : 4; // +5 (nesting 4)
                    break;
                default:
                    if (width > 100 || height > 100) { // +5 (nesting 4) +1 (||)
                        kind += 5;
                    }
                }
            }
        }
    }
    return kind;
}
```

```text
src/shapes.cpp:6: Error CX-02 geo::classify: cognitive complexity 26 (threshold 25)
```

**How it counts:**

- **+1 plus the nesting level:** `if` (not `else if`), `match` / `switch`, `for`, `while`, `loop`, `do`,
  `let ... else`, and in C++ `catch` and `? :`.
- **+1 (no nesting cost):** `else if`, `else`.
- **The nesting level increases by 1** inside the bodies of these constructs, and inside closures and lambdas.
- **Boolean operators:** +1 for each sequence of the same operator. `a && b && c` is +1. `a && b || c` is +2.
- **Jumps:** +1 for `break 'label` and `continue 'label` in Rust, and for `goto` in C++. A `break`, `continue`,
  `return` or `?` without a label is +0.
- **Recursion:** +1 when the function calls itself.

A `match` or `switch` counts one time. Its arms or cases do not add.

**Defaults:** `warn = 15`, `error = 25`.

### CX-03 Nesting depth

**What it measures:** the deepest level of nested blocks in a function. The function body is level 0.

**Example (Rust):** the `if *item > 100` block in `shipping_cost` (see `CX-01`) is inside `for`, `if`, `if` and
`if`:

```text
src/orders.rs:13: Warning CX-03 orders::shipping_cost: nesting depth 5 (threshold 4)
```

**What increases the depth:**

- Rust: the bodies of `if`, `match` arms, `for`, `while`, `loop`, closures, `unsafe { }` and `async { }`.
- C++: the bodies of `if`, `switch`, `for`, range `for`, `while`, `do`, `try`, `catch` and lambdas.

An `else if` chain does not increase the depth. An `else` body has the same depth as its `if` body. A `catch` body
has the same depth as its `try` body.

**Defaults:** `warn = 4`, `error = 6`. The finding points at the start of the deepest block.

---

## Size

### SZ-01 Function length

**What it measures:** the lines of code of a function, from its first attribute (Rust) or `template` line (C++) to
its closing brace. A line of code has at least one character that is not a space and not part of a comment. Blank
lines and comments (also doc comments) do not count. A nested function does not count for its parent.

**Example (Rust):** a function with 52 lines of code:

```rust
pub fn long_function(x: u32) -> u32 {
    let mut total = x;
    total += 1;
    total += 2;
    // ... 45 more lines ...
    total += 48;
    total
}
```

```text
src/long.rs:1: Warning SZ-01 long::long_function: function length 52 (threshold 50)
```

**Defaults:** `warn = 50`, `error = 100`.

### SZ-02 File length

**What it measures:** the lines of code of a file, without test code. A `#[cfg(test)] mod tests { }` block at the
end of a Rust file does not count.

**Example (Rust):** a file with 167 small functions of 3 lines each (501 lines of code):

```text
src/big.rs:1: Warning SZ-02 big: file length 501 (threshold 500)
```

**Defaults:** `warn = 500`, `error = 1000`.

### SZ-03 Parameter count

**What it measures:** the number of parameters of a function.

**Example (Rust):**

```rust
pub fn send(to: &str, cc: &str, subject: &str, body: &str, retries: u32) -> bool {
    !to.is_empty() && !cc.is_empty() && !subject.is_empty() && !body.is_empty() && retries > 0
}
```

```text
src/rules.rs:1: Warning SZ-03 rules::send: parameter count 5 (threshold 5)
```

**Notes:**

- Rust: `self`, `&self`, `&mut self` do not count. A destructured parameter (`(a, b): (u32, u32)`) counts as 1.
- C++: a parameter with a default value counts. `(void)` is 0. A C-style `...` counts as 1. Template parameters and
  `this` do not count.

**Defaults:** `warn = 5`, `error = 7`.

---

## Duplication

A duplication finding is about a group of copies. Each copy gets one finding. The value is the number of copies in
the group. The message names the other copies.

Pierzu looks at function bodies and blocks with at least 6 lines of code and at least 50 tokens, outside test code.
When a copied block is inside a copied function, Pierzu reports only the function.

### DU-01 Exact clones

**What it measures:** code that is the same after Pierzu removes spaces and comments.

**Example (Rust):** two functions with the same body:

```rust
pub fn total_with_tax(prices: &[u32]) -> u32 {
    let mut total = 0;
    for price in prices {
        if *price > 1000 {
            total += price * 121 / 100;
        } else if *price > 100 {
            total += price * 110 / 100;
        } else {
            total += price + 1;
        }
    }
    total
}

pub fn total_with_vat(prices: &[u32]) -> u32 {
    // ... the same body ...
}
```

```text
src/prices.rs:6: Warning DU-01 prices::total_with_tax: exact clone of src/prices.rs:20 prices::total_with_vat; group size 2 (threshold 2)
src/prices.rs:20: Warning DU-01 prices::total_with_vat: exact clone of src/prices.rs:6 prices::total_with_tax; group size 2 (threshold 2)
```

The finding points at the opening `{` of the copied block.

**Defaults:** `warn = 2` (every group). No `error` threshold.

### DU-02 Renamed clones

**What it measures:** code that is the same after Pierzu replaces names and literal values. This finds code that
someone copied and then renamed.

**Example (Rust):** the names (`total`, `price`, `sum`, `weight`) and the numbers are different. The structure is
the same:

```rust
pub fn sum_prices(prices: &[u32]) -> u32 {
    let mut total = 0;
    for price in prices {
        if *price > 1000 {
            total += price * 2;
        } else if *price > 100 {
            total += price + 1;
        } else {
            total += 1;
        }
    }
    println!("total: {total}");
    total
}

pub fn sum_weights(weights: &[u32]) -> u32 {
    let mut sum = 0;
    for weight in weights {
        if *weight > 5000 {
            sum += weight * 3;
        } else if *weight > 500 {
            sum += weight + 7;
        } else {
            sum += 2;
        }
    }
    println!("sum: {sum}");
    sum
}
```

```text
src/rules.rs:40: Warning DU-02 rules::sum_prices: renamed clone of src/rules.rs:55 rules::sum_weights; group size 2 (threshold 2)
src/rules.rs:55: Warning DU-02 rules::sum_weights: renamed clone of src/rules.rs:40 rules::sum_prices; group size 2 (threshold 2)
```

**Notes:**

- Pierzu keeps keywords, primitive types (`u32`, `int`), `true`, `false`, `nullptr` and macro names (`println!`).
- A group that `DU-01` already reports is not reported again.

**Defaults:** `warn = 2` (every group). No `error` threshold.

---

## Escape hatches

### EH-01 Unsafe code and type escapes

**What it finds:** code that goes around the checks of the compiler.

**Example (Rust):**

```rust
pub fn first_byte(data: &[u8]) -> u8 {
    unsafe { *data.as_ptr() }
}

pub fn small(value: u64) -> u8 {
    value as u8
}
```

```text
src/rules.rs:6: Warning EH-01 rules::first_byte: `unsafe` block
src/rules.rs:10: Info EH-01 rules::small: `as` cast to a number type can truncate the value
```

**Example (C++):**

```cpp
int to_int(double value) {
    return (int)value;
}

char* bytes(int* data) {
    return reinterpret_cast<char*>(data);
}
```

```text
rules.cpp:7: Warning EH-01 to_int: C-style cast
rules.cpp:11: Warning EH-01 bytes: `reinterpret_cast` / `const_cast` bypasses the type system
```

**Patterns:**

| Rust | C++ | Severity |
|---|---|---|
| `unsafe { }` block, `unsafe fn`, `unsafe impl` | `reinterpret_cast`, `const_cast`, C-style cast `(T)x`, `asm` | Warning |
| `transmute`, `transmute_copy` | | Error |
| `as` cast to a number type (`u8`, `i32`, `f64`, ...) | `static_cast` to a number type | Info |

An `as` cast to a pointer or a trait object is not reported. A cast to `void` in C++ is not reported here (see
`ER-01`).

### EH-02 Lint suppressions

**What it finds:** code that switches off a compiler or linter warning. One finding for each switched-off lint.
This metric also runs on test code.

**Example (Rust):**

```rust
#![allow(unused)]
mod big;
mod long;
mod rules;

#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn Run() {}
```

```text
src/lib.rs:1: Error EH-02 crate: `unused` is switched off for the whole crate
src/lib.rs:6: Warning EH-02 crate: `clippy::too_many_arguments` is switched off
src/lib.rs:6: Info EH-02 crate: `non_snake_case` is switched off
```

**Example (C++):**

```cpp
#pragma GCC diagnostic ignored "-Wunused-variable"

int to_int(double value) {
    return (int)value;  // NOLINT(bugprone-narrowing-conversions)
}
```

```text
rules.cpp:4: Warning EH-02 rules.cpp: `-Wunused-variable` is switched off
rules.cpp:7: Warning EH-02 rules.cpp: `bugprone-narrowing-conversions` is switched off
```

**Patterns and severities:**

- Rust: `#[allow(...)]`, `#[expect(...)]`, `#![allow(...)]`, also inside `cfg_attr(...)`.
  - `#![allow]` / `#![expect]` at the crate root (`src/lib.rs`, `src/main.rs`, `src/bin/*.rs`): Error.
  - `clippy::*`, `dead_code`, `unused*`, `warnings`: Warning.
  - Other lints and lint groups (for example `non_snake_case`, `nonstandard_style`): Info.
- C++ (all Warning): `#pragma warning(disable: ...)`, `#pragma warning(suppress: ...)`,
  `#pragma GCC diagnostic ignored "..."`, `#pragma clang diagnostic ignored "..."`, `_Pragma(...)`, `__pragma(...)`,
  and `NOLINT`, `NOLINTNEXTLINE`, `NOLINTBEGIN` comments.

### EH-03 Skipped tests

**What it finds:** tests that do not run. This metric runs only on test code.

**Example (Rust):**

```rust
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "slow"]
    fn sends_mail() {}

    // #[test]
    fn old_test() {}
}
```

```text
src/rules.rs:73: Warning EH-03 rules: test `sends_mail` is skipped: slow
src/rules.rs:76: Warning EH-03 rules: commented-out test `// #[test]`
```

**Example (C++, Google Test):**

```cpp
TEST(Shapes, DISABLED_Area) {
    EXPECT_EQ(1, 1);
}

TEST(Shapes, Perimeter) {
    GTEST_SKIP();
}
```

```text
shapes_test.cpp:3: Warning EH-03 shapes_test.cpp: test `DISABLED_Area` is skipped
shapes_test.cpp:8: Warning EH-03 shapes_test.cpp: a test skips itself with `GTEST_SKIP()`
```

**Patterns (all Warning):**

- Rust: a test with `#[ignore]`; a commented-out `// #[test]` or `// #[tokio::test]`.
- C++: a Google Test name that starts with `DISABLED_`; `GTEST_SKIP()`; a Catch2 test with the tag `[.]` or
  `[!hide]`; `doctest::skip()`; a commented-out `// TEST(`, `// TEST_F(`, `// TEST_P(`, `// TEST_CASE(` or
  `// BOOST_AUTO_TEST_CASE(`.

---

## Error handling

### ER-01 Swallowed errors

**What it finds:** code that ignores an error.

**Example (Rust):**

```rust
pub fn save(path: &str) {
    let _ = std::fs::remove_file(path);
}

pub fn parse(text: &str) -> u32 {
    match text.parse::<u32>() {
        Ok(value) => value,
        Err(_) => {}
    }
    0
}
```

```text
src/rules.rs:14: Warning ER-01 rules::save: `let _ =` discards the result of a call
src/rules.rs:20: Warning ER-01 rules::parse: an `Err` arm that does nothing ignores the error
```

**Example (C++):**

```cpp
void load() {
    try {
        stop();
    } catch (...) {
    }
}
```

```text
rules.cpp:21: Warning ER-01 load: an empty `catch` swallows the exception
```

**Patterns:**

| Rust | C++ | Severity |
|---|---|---|
| `let _ = call();` | an empty `catch` block | Warning |
| `x.ok();` as a statement (the result is discarded) | `(void)call();` | Rust: Warning. C++: Info |
| `Err(_) => {}` or `Err(..) => ()` | | Warning |
| `if let Err(_) = call() {}` with an empty block | | Warning |

Not reported:

- `let _ = writeln!(...)` and other macros.
- `let _guard = ...` (a named binding).
- A block with only a comment, for example `Err(_) => { /* the file can be missing */ }`. The comment tells why.

### ER-02 Panicking shortcuts

**What it finds:** calls that stop the program on an error. This metric does not run on test code.

**Example (Rust):**

```rust
pub fn first_item(order: &Order) -> u32 {
    *order.items.first().unwrap()
}

pub fn config() -> String {
    std::env::var("HOME").expect("HOME is set")
}

pub fn fail() {
    panic!("cannot continue");
}
```

```text
src/orders.rs:36: Warning ER-02 orders::first_item: `.unwrap()` panics on `None` / `Err`
src/rules.rs:26: Info ER-02 rules::config: `.expect(..)` panics on `None` / `Err`
src/rules.rs:30: Warning ER-02 rules::fail: `panic!`
```

**Example (C++):**

```cpp
void stop() {
    std::exit(1);
}
```

```text
rules.cpp:15: Warning ER-02 stop: the call ends the program
```

**Patterns:**

- Rust: `.unwrap()` (Warning), `panic!` (Warning), `.expect(...)` (Info: the message tells why, but it still
  panics).
- C++ (Warning): calls to `abort`, `exit`, `quick_exit`, `terminate` (also with `std::` or `::`), and `_Exit`.

Not reported:

- Rust: `unwrap_or`, `unwrap_or_else`, `unwrap_or_default`, `unwrap_err`, `assert!`; code in `const` and `static`
  initializers; files named `build.rs`; `.unwrap()?` and `.expect(..)?`.
- C++: `throw` (exceptions are normal error handling in C++) and `.value()`.

To accept this metric in some files (for example `src/main.rs`), use `allow_in` (see [Configuration](configuration.md)).

---

## Incomplete code

### IN-01 Stubs and placeholders

**What it finds:** code that is not finished.

**Example (Rust):**

```rust
pub fn export() -> String {
    todo!()
}

// FIXME: use a real cache
pub fn cache() {}
```

```text
src/rules.rs:34: Error IN-01 rules::export: unfinished code (`todo!` / `unimplemented!`)
src/rules.rs:37: Info IN-01 rules: marker comment (TODO, FIXME, XXX, HACK)
```

**Example (C++):**

```cpp
void report() {
    throw std::runtime_error("not implemented");
}
```

```text
rules.cpp:26: Error IN-01 report: unfinished code (throws "not implemented")
```

**Patterns:**

- Rust: `todo!` and `unimplemented!` (Error). `unreachable!` is not reported.
- C++: a `throw` with a text that contains `not implemented` or `unimplemented`, in any case (Error).
- Both: a comment with the word `TODO`, `FIXME`, `XXX` or `HACK`, in capital letters (Info). Comments in test code
  are not reported.

---

## Change scope

### CH-01 Diff size

**What it measures:** the size of a change. It runs only with `pierzu check --base <ref>`. Pierzu compares the
current commit with the merge-base of `<ref>`. There are two IDs:

- `CH-01.lines`: lines added plus lines deleted.
- `CH-01.files`: the number of changed files.

**Example:** a branch adds 8 lines to `src/lib.rs`. `pierzu.toml` sets low thresholds for the example:

```toml
[metrics."CH-01.lines"]
warn = 3
error = 10

[metrics."CH-01.files"]
warn = 1
```

```sh
pierzu check . --base main
```

```text
<diff>:1: Warning CH-01.files <diff>: files changed 1 (threshold 1)
<diff>:1: Warning CH-01.lines <diff>: lines changed 8 (threshold 3)
```

**Notes:**

- The file and the unit of the findings are `<diff>`, and the line is 1.
- Not counted: `Cargo.lock`, submodules, binary files, files under `fixtures/` and `target/`, generated files, files
  outside the analyzed path, and paths that `ignore` in `pierzu.toml` lists.
- These findings are never in the baseline and never fail the ratchet. They do not change the health score.
- `allow_in` is not possible for these IDs.

**Defaults:** `CH-01.lines`: `warn = 400`, `error = 1000`. `CH-01.files`: `warn = 15`, `error = 40`.

---

## Built-in findings

### PZ-PARSE Parse errors

**What it finds:** code that the parser cannot read. Pierzu does not measure the functions that contain it. The
metrics that run on the whole file (for example `SZ-02`, `EH-02`) do not run on that file.

```cpp
int broken( {
    return 0;
}
```

```text
broken.cpp:1: Info PZ-PARSE broken.cpp: code the parser cannot read (first at line 1); units containing it were not measured
```

There is one finding for each file. It points at the first error. The severity is Info. You cannot change it or
switch it off.

### PZ-SUPPRESS Suppression problems

**What it finds:** a `// pierzu-ignore` comment with a problem. See
[Suppressing findings](suppressing-findings.md#mistakes-pz-suppress).

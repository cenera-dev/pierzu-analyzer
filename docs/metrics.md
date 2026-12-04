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
  `#[tokio::test]`) or with `#[rstest]`, and files under `tests/`, `benches/` and `examples/`.
- C++: files under `tests/`, `test/`, `benches/`, `examples/`, files named `*_test.*`, `*_tests.*` or `test_*.*`, and
  the bodies of Google Test, Catch2, doctest, Boost.Test and sueve test macros (`TEST(...)`, `TEST_CASE(...)`,
  `SUEVE_TEST(...)`, ...).

Pierzu does not expand macros. Code inside a Rust macro call (for example `println!(...)`) does not count for
complexity.

## Summary

| Name | Title | Kind | Default `warn` | Default `error` |
|---|---|---|---|---|
| [`cyclomatic_complexity`](#cyclomatic_complexity) | Cyclomatic complexity | value, per function | 10 | 20 |
| [`cognitive_complexity`](#cognitive_complexity) | Cognitive complexity | value, per function | 15 | 25 |
| [`nesting_depth`](#nesting_depth) | Nesting depth | value, per function | 4 | 6 |
| [`function_length`](#function_length) | Function length | value, per function | 50 | 100 |
| [`file_length`](#file_length) | File length | value, per file | 500 | 1000 |
| [`parameter_count`](#parameter_count) | Parameter count | value, per function | 5 | 7 |
| [`exact_clones`](#exact_clones) | Exact clones | value, across files | 2 | (none) |
| [`renamed_clones`](#renamed_clones) | Renamed clones | value, across files | 2 | (none) |
| [`reimplemented_helpers`](#reimplemented_helpers) | Reimplemented helpers | rule, only with `--changed-since` | | |
| [`unsafe_code`](#unsafe_code) | Unsafe code and type escapes | rule | | |
| [`lint_suppressions`](#lint_suppressions) | Lint suppressions | rule | | |
| [`skipped_tests`](#skipped_tests) | Skipped tests | rule | | |
| [`swallowed_errors`](#swallowed_errors) | Swallowed errors | rule | | |
| [`panicking_shortcuts`](#panicking_shortcuts) | Panicking shortcuts | rule | | |
| [`stubs`](#stubs) | Stubs and placeholders | rule | | |
| [`fake_implementations`](#fake_implementations) | Fake implementations | rule | | |
| [`tests_without_assertions`](#tests_without_assertions) | Tests without assertions | rule | | |
| [`unreadable_code`](#unreadable_code) | Parse errors | built in | | |
| [`suppression_problem`](#suppression_problem) | Suppression problems | built in | | |

In the examples, the line numbers are the lines in the example files.

---

## Complexity

### cyclomatic_complexity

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
src/orders.rs
  7  warning  cyclomatic_complexity  orders::shipping_cost
     cyclomatic complexity 11 (threshold 10)
```

**What counts (+1 each):**

| Rust | C++ |
|---|---|
| `if`, `else if`, `if let` | `if`, `else if`, `if constexpr` |
| `while`, `while let`, `for` | `while`, `do`, `for`, range `for` |
| a `match` with two arms or more: +1 one time | a `switch` with a `case` that has a value: +1 one time |
| a match guard (`x if x > 0 =>`) | `? :` |
| `let ... else` | each `catch` |
| each `&&` and `||` in the condition of an `if` or a `while`, or in a match guard | each `&&`, `||`, `and`, `or` in the condition of an `if`, `for`, `while`, `do` or `? :` |

A `match` or a `switch` is one decision. The number of arms or cases does not change the count:

```rust
fn day_name(day: u8) -> &'static str {
    match day {                 // +1 for the match
        0 => "Sunday",          // +0
        1 => "Monday",          // +0
        _ => "unknown",         // +0
    }
}
```

The complexity of `day_name` is 2. Add 100 arms and it is still 2.

An `&&` or a `||` counts only when it is in a condition: the condition of an `if`, a loop, a match guard or (C++)
a `? :`. When you store, pass or return the result outside a condition, it does not count:

```rust
fn can_ship(paid: bool, packed: bool) -> bool {
    if paid && packed {         // +1 for the if, +1 for the &&
        log_ready();
    }
    let ready = paid && packed; // +0: stored
    send(paid || packed);       // +0: passed
    paid && packed              // +0: returned
}
```

The complexity of `can_ship` is 3. In `if send(paid || packed) { ... }`, the `||` is in the condition of the `if`,
so it counts.

**What does not count:** `else`, `default`, `loop`, `?`, `return`, `break`, `continue`, `goto`, `throw`, macro
calls, and closures or lambdas themselves (the decisions inside them count for the function). An `&&` or a `||`
inside a closure or a lambda counts only when it is in a condition inside that closure or lambda. In C++, an `&&`
in the init-statement of an `if` (`if (bool ok = a && b; ok)`) does not count.

**Defaults:** `warn = 10`, `error = 20`. The finding points at the line of the function name.

### cognitive_complexity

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
src/shapes.cpp
  6  error  cognitive_complexity  geo::classify
     cognitive complexity 26 (threshold 25)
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

### nesting_depth

**What it measures:** the deepest level of nested blocks in a function. The function body is level 0.

**Example (Rust):** the `if *item > 100` block in `shipping_cost` (see `cyclomatic_complexity`) is inside `for`, `if`, `if` and
`if`:

```text
src/orders.rs
  13  warning  nesting_depth  orders::shipping_cost
      nesting depth 5 (threshold 4)
```

**What increases the depth:**

- Rust: the bodies of `if`, `match` arms, `for`, `while`, `loop`, closures, `unsafe { }` and `async { }`.
- C++: the bodies of `if`, `switch`, `for`, range `for`, `while`, `do`, `try`, `catch` and lambdas.

An `else if` chain does not increase the depth. An `else` body has the same depth as its `if` body. A `catch` body
has the same depth as its `try` body.

**Defaults:** `warn = 4`, `error = 6`. The finding points at the start of the deepest block.

---

## Size

### function_length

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
src/long.rs
  1  warning  function_length  long::long_function
     function length 52 (threshold 50)
```

**Defaults:** `warn = 50`, `error = 100`.

### file_length

**What it measures:** the lines of code of a file, without test code. A `#[cfg(test)] mod tests { }` block at the
end of a Rust file does not count.

**Example (Rust):** a file with 167 small functions of 3 lines each (501 lines of code):

```text
src/big.rs
  1  warning  file_length  big
     file length 501 (threshold 500)
```

**Defaults:** `warn = 500`, `error = 1000`.

### parameter_count

**What it measures:** the number of parameters of a function.

**Example (Rust):**

```rust
pub fn send(to: &str, cc: &str, subject: &str, body: &str, retries: u32) -> bool {
    !to.is_empty() && !cc.is_empty() && !subject.is_empty() && !body.is_empty() && retries > 0
}
```

```text
src/rules.rs
  1  warning  parameter_count  rules::send
     parameter count 5 (threshold 5)
```

**Notes:**

- Rust: `self`, `&self`, `&mut self` do not count. A destructured parameter (`(a, b): (u32, u32)`) counts as 1.
- C++: a parameter with a default value counts. `(void)` is 0. A C-style `...` counts as 1. Template parameters and
  `this` do not count.

**Defaults:** `warn = 5`, `error = 7`.

---

## Duplication

An `exact_clones` or `renamed_clones` finding is about a group of copies. Each copy gets one finding. The value is the
number of copies in the group. The message names the other copies.

For these two metrics, Pierzu looks at function bodies and blocks with at least 6 lines of code and at least 50
tokens, outside test code. When a copied block is inside a copied function, Pierzu reports only the function.

`reimplemented_helpers` is a rule. It reports one new function that is almost a copy of an old one.

### exact_clones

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
src/prices.rs
   6  warning  exact_clones  prices::total_with_tax
      exact clone of src/prices.rs:20 prices::total_with_vat; group size 2 (threshold 2)
  20  warning  exact_clones  prices::total_with_vat
      exact clone of src/prices.rs:6 prices::total_with_tax; group size 2 (threshold 2)
```

The finding points at the opening `{` of the copied block.

**C++ const overloads:** C++ often needs a const and a non-const version of one function. They can have the same
body:

```cpp
class Shelf {
public:
    const int& item(std::size_t index) const {
        // ... checks ...
        return items_[index];
    }
    int& item(std::size_t index) {
        // ... the same checks ...
        return items_[index];
    }
};
```

Pierzu does not report this group, or the copied blocks inside the two bodies. The two functions are in the same
file, they have the same name, and their declarations are different only in `const`. Pierzu reports the copies when
the declarations are different in more than `const` (for example, a parameter type), or when the two functions are
in different files.

**Defaults:** `warn = 2` (every group). No `error` threshold.

### renamed_clones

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
src/rules.rs
  40  info  renamed_clones  rules::sum_prices
      renamed clone of src/rules.rs:55 rules::sum_weights; group size 2 (threshold 2)
  55  info  renamed_clones  rules::sum_weights
      renamed clone of src/rules.rs:40 rules::sum_prices; group size 2 (threshold 2)
```

**Notes:**

- Pierzu keeps keywords, primitive types (`u32`, `int`), `true`, `false`, `nullptr` and macro names (`println!`).
- A group that `exact_clones` already reports is not reported again.
- C++: `exact_clones` does not report the const and the non-const overload of one function. When a third function
  is a renamed copy of them, Pierzu reports the three functions as one renamed group.
- A renamed clone is an `Info`, not a `Warning`. Small idioms (a loop that sums, a check that returns early) often
  look the same after Pierzu replaces the names. Read the group and decide if the code is a real copy. An `Info`
  does not lower the health score.
- `warn` sets the smallest group that Pierzu reports. If you set an `error` threshold, a group of that size or
  larger is an `Error`.

**Defaults:** `warn = 2` (every group, as `Info`). No `error` threshold.

### reimplemented_helpers

**What it finds:** a new function that is almost a copy of a function that the project already has. Use the old
function instead of the new copy. This rule runs only when you check a change with `--changed-since` (see
[Checking a change](checking-a-change.md)). A plain `pierzu check` does not report it.

**Example (Rust):** `main` has `total` in `src/prices.rs`:

```rust
pub fn total(prices: &[u32], discount: u32) -> u32 {
    let mut sum = 0;
    for price in prices {
        if *price > 1000 {
            sum += price * 9 / 10;
        } else {
            sum += price;
        }
    }
    if sum > discount {
        sum -= discount;
    }
    let minimum = discount / 4;
    if sum < minimum {
        sum = minimum;
    }
    sum + sum / 5
}
```

Your branch adds `invoice_total` in `src/invoices.rs`. It has other names and one more `+ 1` at the end:

```rust
pub fn invoice_total(amounts: &[u32], rebate: u32) -> u32 {
    let mut sum = 0;
    for amount in amounts {
        if *amount > 1000 {
            sum += amount * 9 / 10;
        } else {
            sum += amount;
        }
    }
    if sum > rebate {
        sum -= rebate;
    }
    let minimum = rebate / 4;
    if sum < minimum {
        sum = minimum;
    }
    sum + sum / 5 + 1
}
```

```sh
pierzu check . --changed-since main
```

```text
src/invoices.rs
  1  info  reimplemented_helpers  invoices::invoice_total (new)
     looks like `prices::total` (src/prices.rs:1, 94% similar); reuse it
     hint: Call the existing function, with what differs as a parameter, instead of adding a near copy of it.

----------------------------------------
compared with  main (4e8db6a8d1)
new or worse   0 findings
information    1 finding
measured       100% of the code lines
```

The finding points at the name of the new function. The message names the old function and the place where it is
now. The exit code is `0`: an `Info` does not fail the check.

**How Pierzu compares two functions:** Pierzu replaces the literal values in the bodies, as for `renamed_clones`.
Pierzu also replaces these names:

- the names of parameters and local variables;
- the names of types, for example `Mesh` in `ResourcePool<Mesh, MeshHandle>`;
- the names of type parameters, also where the code uses one as a value or a scope: `T` in `T(value)` and `T::create()`.
  These are the type parameters of the function and of the class, `impl` or trait that contains it. Example: `T` in
  `template <typename T>`, `fn f<T>` and `impl<T>`;
- the name of a call of the function itself.

Pierzu keeps all other names as you write them: enum values, fields, namespaces and the functions that the bodies call.
Two functions with the same shape that call different functions are less similar. Two functions that map the values of
different enums are also less similar. Example: a `switch` that maps `VkFormat` values to `ColorFormat` values is not a
copy of a `switch` that maps `ShaderSet` values to shader pairs. A template helper and a copy of it for one class or
struct are similar. Example: `create_with_slots<Owner, T, HandleType>` and a copy of it that creates the pool of meshes.
Pierzu keeps the built-in types as you write them, for example `int` and `u32`. Pierzu also keeps a type that the code
uses as a value or a scope, for example `Mesh` in `Mesh(id)` and `Mesh::create()`. Pierzu keeps the variant in
`Event::Key { code }`, because it can be an enum value.

Then Pierzu takes each run of 5 tokens in a row. The similarity is the number of runs that both bodies have, divided by
the number of runs that one or both bodies have.

Pierzu reports a function when all of these are true:

- The function is new: the code before your change has no function with its full name. A function that you move
  or rename is not new. A new overload of a name that the code already has is not new.
- An old function has a similarity of 75% or more. An old function is a function of the code before your change
  that is still in the same file, with the same name, in the same language. Pierzu compares it as it is after your
  change. When more functions are similar, the message names the most similar one.
- Both bodies have 30 tokens or more.
- Neither function is test code.
- Neither function implements a method that other code declares: a Rust trait method, a C++ `virtual`, `override`
  or `final` method, or a method of a C++ class with a base class.
- The new function is not a C++ function defined with its scope (`int Cart::total(...) {...}`), unless Pierzu finds
  the class and the class declares the method as a plain member.

Not reported:

- A copy that `exact_clones` or `renamed_clones` reports: they already show it. Pierzu does not report the new
  function when one block of it is in a clone group with a block of a similar old function.
- A function that is similar only to another new function.
- A function that is similar only to a function that your change deletes or renames.
- A function that gets the body of an old function, when the old function now only calls it.

**Settings:** the rule has no thresholds. The similarity (75%) and the size (30 tokens) are fixed. To switch the rule
off, write this in `pierzu.toml`:

```toml
[metrics.reimplemented_helpers]
enabled = false
```

To keep a near copy on purpose, put `// pierzu-ignore reimplemented_helpers: <reason>` directly above the new
function. Pierzu never reports this comment as a suppression that suppresses nothing.

---

## Escape hatches

### unsafe_code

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
src/rules.rs
   6  warning  unsafe_code  rules::first_byte
      `unsafe` block
  10  info     unsafe_code  rules::small
      `as` cast to a number type can truncate the value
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
rules.cpp
   7  warning  unsafe_code  to_int
      C-style cast
  11  warning  unsafe_code  bytes
      `reinterpret_cast` / `const_cast` bypasses the type system
```

**Patterns:**

| Rust | C++ | Severity |
|---|---|---|
| `unsafe { }` block, `unsafe fn`, `unsafe impl` | `reinterpret_cast`, `const_cast`, C-style cast `(T)x`, `asm` | Warning |
| `transmute`, `transmute_copy` | | Error |
| `as` cast to `u8`, `u16`, `u32`, `i8`, `i16` or `i32` | `static_cast` to an integer type (`int`, `long`, `size_t`, ...) | Info |

Rust: an `as` cast to `u64`, `i64`, `u128`, `i128`, `usize` or `isize` is not reported. Most of these casts make
the value wider. Some of them can change the value: `u128 as u64`, `u64 as i64`, `f64 as usize`. Check these casts
yourself. An `as` cast to a pointer or a trait object is not reported.

C++: a `static_cast` to a 64-bit or pointer-sized integer type (`int64_t`, `long long`, `size_t`) is reported. A cast
to `void` is not reported here (see `swallowed_errors`).

A cast to a floating-point type is not reported: Rust `as f32` and `as f64`, C++ `static_cast` to `float`,
`double` or `long double`.

Rust: write a `// SAFETY:` comment that says why the unsafe code is sound. Then Pierzu reports it as `Info`, not as
`Warning`. This is the convention of the clippy lint `undocumented_unsafe_blocks`.

```rust
pub fn first_byte(data: &[u8]) -> u8 {
    // SAFETY: `checked_first_byte` calls this function only with a slice that is not empty.
    unsafe { *data.as_ptr() }
}
```

```text
src/rules.rs
  3  info  unsafe_code  rules::first_byte
     `unsafe` block
```

- Put the comment on its own line directly above the `unsafe` block, `unsafe fn` or `unsafe impl`. Only attributes
  and other comments can be between the comment and the code. A blank line stops the search.
- For an `unsafe` block, you can also put the comment on the first line inside the block. You can also put it above
  the statement, the tail expression or the `match` arm that holds the block. The block can be the value, an argument
  of a call, the receiver of a method call, or the whole body of a closure:

  ```rust
  pub fn run(pass: &Pass, tree: &Tree) -> Result<(), Error> {
      // SAFETY: the pass and the tree are alive.
      check(unsafe { sys::run_pass(pass.raw(), tree.raw()) })?;
      // SAFETY: `message` is a string that ends with a zero byte.
      log(unsafe { CStr::from_ptr(pass.message()) }.to_string_lossy());
      // SAFETY: the callback stays valid while the program runs.
      INSTALL.call_once(|| unsafe { sys::set_callback(Some(forward)) });
      Ok(())
  }
  ```

- A comment above the function does not count. A comment above a `match`, an `if`, a loop or a `let ... else` does not
  count for the blocks in its arms, branches or body. When a closure has more than the `unsafe` block in its body, the
  comment above the outer statement does not count for the `unsafe` block. Put the comment directly above the
  `unsafe` block or the `match` arm.
- `/* SAFETY: ... */` also counts. A doc comment (`/// SAFETY:`) and a comment at the end of a line of code do not
  count.

Rust: for an `unsafe fn`, you can also write a `# Safety` section in its doc comment. This is the convention of the
clippy lint `missing_safety_doc`. The section tells the caller what the caller must make sure of.

```rust
/// Reads the byte at `p`.
///
/// # Safety
///
/// `p` must point to a byte that is valid to read.
pub unsafe fn read_byte(p: *const u8) -> u8 {
    // SAFETY: the caller keeps the contract of `read_byte`.
    unsafe { *p }
}
```

```text
src/bytes.rs
  6  info  unsafe_code  bytes::read_byte
     `unsafe fn`
  8  info  unsafe_code  bytes::read_byte
     `unsafe` block
```

- The heading can have any level, for example `## Safety`. It can be in `///` lines, in a `/** */` comment or in a
  `#[doc = "..."]` attribute.
- A `# Safety` line inside a code example of the doc does not count. Pierzu does not read a heading that ends with `#`, an
  underlined heading (`Safety` above `------`), or a heading after an escape such as `\n` in `#[doc = "..."]`.
- The section counts only for the `unsafe fn`. An `unsafe` block, also the block inside the function, and an
  `unsafe impl` need a `// SAFETY:` comment.

C++: write a `// SAFETY:` comment that says why a `reinterpret_cast`, a `const_cast` or a C-style cast is sound. Then
Pierzu reports the cast as `Info`, not as `Warning`.

```cpp
const NodeView* view_of(const Node* node) {
    // SAFETY: read in place; the layouts are held equal above.
    return reinterpret_cast<const NodeView*>(
        node);
}

int sum_of(const Node* first, const Node* second) {
    return sum(
        // SAFETY: the layouts are held equal above.
        reinterpret_cast<const NodeView*>(first),
        view_of(second));
}
```

```text
src/views.cpp
   3  info  unsafe_code  view_of
      `reinterpret_cast` / `const_cast` bypasses the type system
  10  info  unsafe_code  sum_of
      `reinterpret_cast` / `const_cast` bypasses the type system
```

- Put the comment on its own line directly above the statement, the declaration or the member initializer that holds
  the cast. You can also put it above a part of the statement that starts its own line, for example an argument. Only
  other comments can be between the comment and the code. A blank line stops the search.
- A comment above an `if` or a loop does not count for a cast in its condition or its body. A comment above a function
  or a type does not count. A comment at the end of a line of code does not count.
- A comment above a `for (init; condition; update)` counts for a cast in `init`. It does not count for a cast in the
  condition or the update. A comment above a `do` does not count for a cast in its `while (...)`. Put that part on
  its own line, with its own comment directly above it. In a `do`, the comment goes inside the parentheses.
- A comment above a range-based `for (init; item : range)` or an `if (init; condition)` does not count for a cast in
  `init`.

  ```cpp
  int total_of(const Node* first, const Node* end) {
      int total = 0;
      // SAFETY: the layouts are held equal above.
      for (const NodeView* view = reinterpret_cast<const NodeView*>(first);
           // SAFETY: only compared, never read.
           view != reinterpret_cast<const NodeView*>(end);
           ++view) {
          total += view->value;
      }
      return total;
  }

  int settled_value(const Node* node) {
      int value = 0;
      do {
          value = node->value;
      } while (
          // SAFETY: read in place.
          reinterpret_cast<const NodeView*>(node)->value != value);
      return value;
  }
  ```

  ```text
  src/views.cpp
     4  info  unsafe_code  total_of
        `reinterpret_cast` / `const_cast` bypasses the type system
     6  info  unsafe_code  total_of
        `reinterpret_cast` / `const_cast` bypasses the type system
    19  info  unsafe_code  settled_value
        `reinterpret_cast` / `const_cast` bypasses the type system
  ```

  Without the comment on line 5, Pierzu reports the cast on line 6 as `Warning`.
- `/* SAFETY: ... */` also counts. A Doxygen comment (`/// SAFETY:` or `/** SAFETY: */`) does not count. Write
  `SAFETY:` in capital letters.
- The comment does not change inline assembly (`asm`). A `static_cast` to an integer type is `Info` with or without the
  comment.

C++: the non-const overload of a function often calls the const overload and removes `const` from the result.
Pierzu does not report this `const_cast`:

```cpp
class Shelf {
public:
    const int& item(std::size_t index) const { return items_.at(index); }
    int& item(std::size_t index) {
        return const_cast<int&>(static_cast<const Shelf&>(*this).item(index));   // not reported
    }
    const int& first() const { return items_.front(); }
    int& first() {
        return const_cast<int&>(std::as_const(*this).first());                   // not reported
    }
    int& last() {
        return const_cast<int&>(std::as_const(*this).first());                   // Warning
    }
    void reset(const Shelf& other) {
        const_cast<int&>(other.item(0)) = 0;                                     // Warning
    }

private:
    std::vector<int> items_;
};
```

Pierzu skips a `const_cast` only when all of these conditions are true:

- The `const_cast` is in a member function that is not `const`. A lambda in that function does not count.
- The operand of the `const_cast` calls a member on `static_cast<const X&>(*this)` or `std::as_const(*this)`.
- The called member has the same name as the function. The function `operator[]` can use `[]`.

Pierzu reports every other `const_cast`.

### lint_suppressions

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
src/lib.rs
  1  error    lint_suppressions  crate
     `unused` is switched off for the whole crate
  6  warning  lint_suppressions  crate
     `clippy::too_many_arguments` is switched off
  6  info     lint_suppressions  crate
     `non_snake_case` is switched off
```

**Example (C++):**

```cpp
#pragma GCC diagnostic ignored "-Wunused-variable"

int to_int(double value) {
    return (int)value;  // NOLINT(bugprone-narrowing-conversions)
}
```

```text
rules.cpp
  4  warning  lint_suppressions  rules.cpp
     `-Wunused-variable` is switched off
  7  warning  lint_suppressions  rules.cpp
     `bugprone-narrowing-conversions` is switched off
```

**Patterns and severities:**

- Rust: `#[allow(...)]`, `#[expect(...)]`, `#![allow(...)]`, also inside `cfg_attr(...)`.
  - `#![allow]` / `#![expect]` at the crate root (`src/lib.rs`, `src/main.rs`, `src/bin/*.rs`): Error.
  - `clippy::*`, `dead_code`, `unused*`, `warnings`: Warning.
  - Other lints and lint groups (for example `non_snake_case`, `nonstandard_style`): Info.
- C++ (all Warning): `#pragma warning(disable: ...)`, `#pragma warning(suppress: ...)`,
  `#pragma GCC diagnostic ignored "..."`, `#pragma clang diagnostic ignored "..."`, `_Pragma(...)`, `__pragma(...)`,
  and `NOLINT`, `NOLINTNEXTLINE`, `NOLINTBEGIN` comments.
- C++: Pierzu does not count a `/* NOLINT... */` comment in a `#define` of more than one line when the parser can read
  the macro only without the comment. Pierzu then reads that comment as blank space. See
  [Known limits](known-limits.md#c).

### skipped_tests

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
src/rules.rs
  73  warning  skipped_tests  rules
      test `sends_mail` is skipped: slow
  76  warning  skipped_tests  rules
      commented-out test `// #[test]`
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
shapes_test.cpp
  3  warning  skipped_tests  shapes_test.cpp
     test `DISABLED_Area` is skipped
  8  warning  skipped_tests  shapes_test.cpp
     a test skips itself with `GTEST_SKIP()`
```

**Patterns (all Warning):**

- Rust: a test with `#[ignore]` (also an `#[rstest]` test); a commented-out `// #[test]` or `// #[tokio::test]`.
- C++: a Google Test or a sueve test (`SUEVE_TEST`, `SUEVE_TEST_F`) whose test name or suite name starts with
  `DISABLED_` (for a disabled suite, the finding names
  the test `Suite.Name`, one finding for each test of the suite); `GTEST_SKIP()`; a Catch2 test with the tag `[.]` or
  `[!hide]`; `doctest::skip()`; a commented-out `// TEST(`, `// TEST_F(`, `// TEST_P(`, `// TEST_CASE(` or
  `// BOOST_AUTO_TEST_CASE(`.

---

## Error handling

### swallowed_errors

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
src/rules.rs
  14  warning  swallowed_errors  rules::save
      `let _ =` discards the result of a call
  20  warning  swallowed_errors  rules::parse
      an `Err` arm that does nothing ignores the error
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
rules.cpp
  21  warning  swallowed_errors  load
      an empty `catch` swallows the exception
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
- `let _ = parse("").expect_err("must fail");` and `let _ = parse("").unwrap_err();`. These calls stop the program
  when there is no error, so they check the error.
- A block with only a comment, for example `Err(_) => { /* the file can be missing */ }`. The comment tells why.

### panicking_shortcuts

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
src/orders.rs
  36  warning  panicking_shortcuts  orders::first_item
      `.unwrap()` panics on `None` / `Err`

src/rules.rs
  26  info     panicking_shortcuts  rules::config
      `.expect(..)` panics on `None` / `Err`
  30  warning  panicking_shortcuts  rules::fail
      `panic!`
```

**Example (C++):**

```cpp
void stop() {
    std::exit(1);
}
```

```text
rules.cpp
  15  warning  panicking_shortcuts  stop
      the call ends the program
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

### stubs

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
src/rules.rs
  34  error  stubs  rules::export
      unfinished code (`todo!` / `unimplemented!`)
  37  info   stubs  rules
      marker comment (TODO, FIXME, XXX, HACK)
```

**Example (C++):**

```cpp
void report() {
    throw std::runtime_error("not implemented");
}
```

```text
rules.cpp
  26  error  stubs  report
      unfinished code (throws "not implemented")
```

**Patterns:**

- Rust: `todo!` and `unimplemented!` (Error). `unreachable!` is not reported.
- C++: a `throw` with a text that contains `not implemented` or `unimplemented`, in any case (Error).
- Both: a comment with the word `TODO`, `FIXME`, `XXX` or `HACK`, in capital letters (Info). Comments in test code
  are not reported.

### fake_implementations

**What it finds:** a function that ignores its parameters and returns a constant. The function looks finished, but
it does nothing with its input. This metric does not run on test code.

**Example (Rust):**

```rust
pub struct Order {
    pub items: Vec<u32>,
}

pub fn shipping_cost(order: &Order) -> u32 {
    0
}

pub fn find_customer(id: u64) -> Option<String> {
    None
}

pub fn default_weight(_order: &Order) -> u32 {
    1
}
```

```text
src/stock.rs
  5  info  fake_implementations  stock::shipping_cost
     returns a constant and ignores `order`
  9  info  fake_implementations  stock::find_customer
     returns a constant and ignores `id`
```

`default_weight` is not reported. The name `_order` tells that the function does not use the parameter on purpose.

**Example (C++):**

```cpp
struct Shape {
    virtual ~Shape() = default;
    virtual int corners(int side) const { return 0; }
};

bool is_closed(const Shape& shape) { return true; }

int count(int) { return 0; }
```

```text
src/shapes.cpp
  6  info  fake_implementations  is_closed
     returns a constant and ignores `shape`
```

`corners` is `virtual`, and the parameter of `count` has no name. Pierzu does not report them.

**Patterns (all Info):** the body of the function is only one constant, and the function has a parameter with a
name.

| Rust | C++ |
|---|---|
| a literal (`0`, `0.5`, `""`, `'a'`, `true`) | `return` of a literal (`0`, `0.5`, `""`, `'a'`, `true`, `false`) |
| `None`, `Ok(())`, `Ok` of a literal | `return nullptr;` |
| `Vec::new()`, `String::new()`, `Default::default()`, `T::default()` | `return {};`, `return T{};` |
| an empty struct `T {}` | |
| each of these with `return` | |

Not reported:

- A parameter that does not count: `self` and `this`; in Rust, `_` and a name that starts with `_`; in C++, a
  parameter without a name or with `[[maybe_unused]]`. A function with only such parameters is not reported.
- Rust: a method of a trait (a default method or a method in `impl Trait for Type`), a `const fn`, an `extern`
  function, a function with `#[allow(...)]` or `#[expect(...)]` of an `unused` lint, and a destructured parameter
  (`(x, y): (i32, i32)`).
- Rust: `default()` of a module (`config::default()`). `default()` of a type (`T::default()`) is a constant.
- C++: a `virtual`, `override` or `final` method, a method of a class with a base class (it can override a
  `virtual` method without `override`), a `constexpr` or `consteval` function, and an explicit specialization
  (`template <>`).
- C++: a function defined with its scope (`int Cart::count(int kind) const { ... }`), unless Pierzu finds its class.
  See the example below.
- A negative number (`-1`), `Some(0)`, `T()`, an empty body, and a body with more than one statement.

**Example (C++, a member defined outside its class):**

`include/game/runner.h`:

```cpp
namespace game {
struct Level {};

class Runner {
public:
    bool run(const Level& level) const;
};
}
```

`src/runner.cpp`:

```cpp
#include "game/runner.h"

namespace game {
bool Runner::run(const Level& level) const { return true; }
}
```

```text
src/runner.cpp
  4  info  fake_implementations  game::Runner::run
     returns a constant and ignores `level`
```

Pierzu looks for the class `game::Runner` in the C++ files that it analyzes. It reports `run` only when:

- the files have exactly one definition of a class or a struct `game::Runner` with a body (a definition in each
  branch of an `#if` counts as two),
- the class has no base class,
- the class declares `run`, and no declaration of `run` in it is `virtual`, `override` or `final`,
- Pierzu can read all the code of each file that has `Runner` after `class` or `struct` (an unknown export macro, as
  in `class GAME_API Runner`, can hide a second definition).

If one of these is not true, Pierzu does not report the function. For example, Pierzu does not report a function of
a namespace (`int shop::tax(int price) { ... }`), or a member of a class that two headers define.

Pierzu looks only in the files that it analyzes. It does not look outside the folder that you analyze, or in the
files that `ignore` in `pierzu.toml` leaves out. Run `pierzu check .` at the root of the project: with
`pierzu check src`, Pierzu does not see a second definition of the class in `include/`.

Pierzu finds the class by the name that the definition is written with, inside its namespaces. After
`using namespace game;`, `bool Runner::run(...)` at the top level of the file is `Runner::run`, and Pierzu does not
find `game::Runner`. Pierzu does not report it.

An interface often needs a function that returns a constant. If the constant is correct, write `_` before the name
of the parameter (Rust), or remove the name (C++).

---

## Test quality

### tests_without_assertions

**What it finds:** tests that check nothing. Such a test runs code, but it passes whatever the code does. This metric
runs only on test code.

**Example (Rust):**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_prices() {
        let sum = total(&[1, 2]);
        println!("{sum}");
    }

    #[test]
    fn adds_no_price() {
        assert_eq!(total(&[]), 0);
    }
}
```

```text
src/prices.rs
  9  info  tests_without_assertions  prices
     test `adds_prices` has no assertion; it passes whatever the code does
```

**Example (C++, Google Test):**

```cpp
#include <gtest/gtest.h>

#include "shapes.hpp"

TEST(Shapes, Area) {
    Rect rect{2, 3};
    rect.area();
}

TEST(Shapes, Perimeter) {
    Rect rect{2, 3};
    EXPECT_EQ(rect.perimeter(), 10);
}
```

```text
tests/shapes_test.cpp
  5  info  tests_without_assertions  shapes_test.cpp
     test `TEST(Shapes, Area)` has no assertion; it passes whatever the code does
```

To correct the finding, add an assertion that checks the result. If the test has no use, delete it.

The finding points at the first line of the test: its first attribute (Rust) or its test macro (C++). To keep a test
that checks nothing on purpose, put `// pierzu-ignore tests_without_assertions: <reason>` directly above that line.
In a C++ test that only has to run to its end (for example, a test that only checks that the code compiles), you can
also write `SUCCEED();` in the body:

```cpp
TEST(Shapes, Compiles) {
    Rect rect{2, 3};
    SUCCEED();
}
```

**Tests:**

- Rust: functions with `#[test]`, `#[tokio::test]` or `#[rstest]`.
- C++: the test macros of Google Test, Catch2, doctest and Boost.Test, and `SUEVE_TEST` and `SUEVE_TEST_F`. A Catch2
  `SECTION` is a part of its test.

**Assertions:**

- Rust: a macro whose name starts with `assert`, `debug_assert` or `prop_assert` (for example `assert_eq!`);
  `panic!`, `unreachable!`, `todo!` and `unimplemented!`; `.unwrap()`, `.expect(..)`, `.unwrap_err()` and
  `.expect_err(..)`; in a test that returns a value (a `Result` or another error type): the `?` operator, `ensure!`,
  `bail!` and `Err(..)`; `#[should_panic]` on the test; a call of a function whose name starts with `assert`.
- C++: a call or a macro whose name starts with `EXPECT_`, `ASSERT_`, `GTEST_EXPECT_`, `GTEST_ASSERT_`, `ADD_FAILURE`,
  `CHECK`, `REQUIRE`, `STATIC_CHECK`, `STATIC_REQUIRE`, `BOOST_CHECK`, `BOOST_REQUIRE`, `BOOST_TEST`, `SUEVE_EXPECT_` or
  `SUEVE_ASSERT_`; `FAIL()`, `FAIL_CHECK()`, `GTEST_FAIL()`, `BOOST_FAIL()`, `BOOST_ERROR()`, `SUEVE_FAIL()`,
  `SUEVE_ADD_FAILURE()`; `assert`, `static_assert` and `throw`; a call of the function `abort`, `exit`, `terminate`,
  `quick_exit` or `_Exit` (also with `std::`), because it ends the program; `SUCCEED()`, `GTEST_SUCCEED()` and
  `SUEVE_SUCCEED()`, because the test says that it passes when it runs to its end; a call of `report_failure` or
  `FailureBuilder(..)` with any scope (`sueve::report_failure`, `reporter.report_failure`), with which the tests of
  sueve itself fail.
- Both: a call of a function whose name starts with the word `check`, `expect` or `verify` (for example
  `expect_sum(..)` or `CheckSum(..)`, but not `expected_sum(..)`); a call of a function or a macro of the same file
  whose code has an assertion, also through other functions and macros of the same file. A test is not such a
  function.

An assertion in a closure or a lambda counts. An assertion in a nested function or in a method of a local class does
not count for the test around it.

**Not reported:** a skipped test (see [`skipped_tests`](#skipped_tests)), a C++ test that calls `SKIP(..)`, `SUEVE_SKIP(..)`, `report_skip(..)` or `SkipBuilder(..)`, a test with an empty body, and a test with code that the parser cannot read.

The severity is Info. To add the assertion macros of your own test framework, use `assertion_macros` (see
[Configuration](configuration.md#add-your-own-assertions-assertion_macros)).

---

## Built-in findings

### unreadable_code

**What it finds:** code that the parser cannot read. In a function that contains it:

- Pierzu does not measure `cyclomatic_complexity`, `cognitive_complexity`, `nesting_depth` and the clones.
- Pierzu measures `function_length`. It measures `parameter_count` if the error is in the body.
- Pierzu reports what it finds in the code that it can read, for example `abort()` or `.unwrap()`.
- Pierzu does not report a statement or a block that contains the error, for example a `catch` block.

Pierzu measures the other functions in the same way as in a file without errors. Outside functions, it does not report:

- what the error touches
- a line of `lint_suppressions` or `skipped_tests` that has an error on it
- C++: a statement that belongs to no function. It can be a part of a function or a test that the parser cannot read.

```cpp
int broken( {
    return 0;
}
```

```text
broken.cpp
  1  info  unreadable_code  broken.cpp
     code the parser cannot read (first at line 1); Pierzu did not measure all the code around it
```

C++: Pierzu also gives this finding for a correct preprocessor line that the parser joins with the line below. Example:
`#define ENABLED` with a space at its end. The parser then does not see the function on line 2:

```text
#define ENABLED␠
int hidden() { return 0; }
```

```text
hidden.cpp
  1  info  unreadable_code  hidden.cpp
     the parser joins this preprocessor line with the code below it; Pierzu did not measure all of that code
```

(`␠` shows the space.) The finding changes no other finding: Pierzu measures a function with such a line in it without the
joined code. Delete the space, then run the check again. Pierzu then measures the hidden code and can report new findings.

There is one finding for the errors of each file. It points at the first error. There is also one finding for each joined
line. The severity is Info. You cannot change it or
switch it off.

### suppression_problem

**What it finds:** a `// pierzu-ignore` comment with a problem. See
[Suppressing findings](suppressing-findings.md#mistakes-suppression_problem).

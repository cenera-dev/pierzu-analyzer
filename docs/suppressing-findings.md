# Suppressing findings

This page shows how to accept one finding in the code with a `// pierzu-ignore` comment.

Use a suppression only when the code is correct and a change makes it worse. Always give the reason. To accept
many old findings at once, there is an experimental baseline (see [Baseline and ratchet](baseline-and-ratchet.md)). To accept a metric
in a full file, use `allow_in` (see [Configuration](configuration.md)).

## Suppress a finding on one line

The function `port` calls `.unwrap()`. Pierzu reports `panicking_shortcuts`. The caller checks the text first, so the call is
safe. Write the comment on the line directly above the code:

```rust
pub fn port(text: &str) -> u16 {
    // pierzu-ignore panicking_shortcuts: the port is checked by the caller
    text.parse().unwrap()
}
```

```sh
pierzu check src/config.rs
```

The report has no `panicking_shortcuts` finding for `port`. The summary counts the suppressed finding:

```text
1 finding suppressed
```

## The form of the comment

```text
// pierzu-ignore <metric>[,<metric>...]: <reason>
```

- Start with `//`. Pierzu does not read doc comments (`///`) or block comments (`/* */`) as suppressions.
- Write one or more metric names. Separate them with commas.
- Write `:` and a reason. The reason is necessary.
- Put the comment on its own line.
- Put the comment directly above the code. Other comments, doc comments and attributes can be between the
  suppression and the code. A blank line cannot.

The form is the same in Rust and in C++. This C++ function calls `std::exit`, which gives `panicking_shortcuts`:

```cpp
void stop() {
    // pierzu-ignore panicking_shortcuts: the watchdog restarts the process
    std::exit(1);
}
```

## Suppress the findings of a function

Put the comment directly above the function. It applies to the whole function. This example suppresses three
metrics:

```rust
// pierzu-ignore cyclomatic_complexity,cognitive_complexity,nesting_depth: the price table of the carrier; rewritten in the next release
pub fn shipping_cost(order: &Order) -> u32 {
    let mut cost = 0;
    for item in &order.items {
        // ... many if statements ...
    }
    cost
}

pub fn first_item(order: &Order) -> u32 {
    *order.items.first().unwrap()
}
```

```sh
pierzu check src/orders.rs
```

```text
src/orders.rs:37: Warning panicking_shortcuts orders::first_item: `.unwrap()` panics on `None` / `Err`
src/orders.rs: health 97/100
1 finding (0 errors, 1 warning, 0 info) in 1 file
3 findings suppressed
health 97/100
```

In the JSON report, the number is in `summary.suppressed`:

```json
  "summary": {
    "files": 1,
    "findings": 1,
    "errors": 0,
    "warnings": 1,
    "info": 0,
    "suppressed": 3,
    "score": 97
  },
```

## How far a suppression goes

A suppression applies to:

- the full statement or expression that starts on the next line, or
- the full function, when a function starts on the next line. This includes its attributes and, in C++, its
  `template <...>` line.

A suppression does not apply to:

- the functions in an `impl`, `class`, `mod` or `namespace` below the comment. Put the comment above each function.
- functions that are inside the function below the comment.
- findings for a full file (for example `file_length`). These point at line 1. You cannot suppress them now.
  Use `allow_in` in `pierzu.toml`.

## Mistakes: `suppression_problem`

Pierzu checks each `pierzu-ignore` comment. A comment with a mistake does not suppress anything and gives a
`suppression_problem` finding. This file has four mistakes:

```rust
pub fn host(text: &str) -> String {
    // pierzu-ignore panicking_shortcuts
    text.parse().unwrap()
}

pub fn user(text: &str) -> String {
    text.parse().unwrap() // pierzu-ignore panicking_shortcuts: always valid
}

// pierzu-ignore panics: no such metric
pub fn timeout(text: &str) -> u32 {
    text.len() as u32
}

// pierzu-ignore cyclomatic_complexity: this function was complex once
pub fn retries() -> u32 {
    3
}
```

```text
src/config.rs:7: Warning suppression_problem config::host: a suppression needs a reason: `// pierzu-ignore <metric>: <reason>`
src/config.rs:8: Warning panicking_shortcuts config::host: `.unwrap()` panics on `None` / `Err`
src/config.rs:12: Warning panicking_shortcuts config::user: `.unwrap()` panics on `None` / `Err`
src/config.rs:12: Warning suppression_problem config::user: a suppression must be on its own line, directly above the code
src/config.rs:15: Warning suppression_problem config: unknown metric panics; the metrics you can suppress are cognitive_complexity, cyclomatic_complexity, exact_clones, file_length, function_length, lint_suppressions, nesting_depth, panicking_shortcuts, parameter_count, renamed_clones, skipped_tests, stubs, swallowed_errors, unreadable_code, unsafe_code
src/config.rs:17: Info unsafe_code config::timeout: `as` cast to a number type can truncate the value
src/config.rs:20: Info suppression_problem config: suppresses nothing: no cyclomatic_complexity finding on the code below
```

| Message | Severity | Cause | Fix |
|---|---|---|---|
| `a suppression needs a reason` | Warning | There is no `: <reason>`. | Add the reason. |
| `a suppression must name the metrics it suppresses` | Warning | There is no metric name (`// pierzu-ignore: <reason>`). | Add the name. |
| `a suppression must be on its own line, directly above the code` | Warning | The comment is at the end of a line of code. | Move the comment to the line above. |
| `unknown metric panics` | Warning | No metric has this name. | Use a name from the message. See [Metrics](metrics.md). |
| `suppresses nothing` | Info | The comment is correct, but there is no finding of this metric on the code below. Possibly the code is better now, or the comment is in the wrong place. | Remove the comment, or move it. |

A `Warning` from `suppression_problem` costs health and can fail the ratchet, like other warnings. The `Info` costs nothing
and never fails.

A suppression for a metric that is off in `pierzu.toml` gives no `suppression_problem` finding.

## Suppressions and the health score

A suppressed finding costs nothing in the [health score](health-score.md). It does not go into the baseline. Thus
each suppression must have a good reason. Reviewers can find all suppressions with a text search for
`pierzu-ignore`.

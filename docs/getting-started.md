# Getting started

This page shows how to install Pierzu and check your first project.

## Install Pierzu

You need Rust (with `cargo`) and git.

1. Get a copy of the Pierzu repository.
2. Go to the folder of the copy.
3. Install the `pierzu` program:

```sh
cargo install --path crates/pierzu-cli
```

4. Make sure that the program works:

```sh
pierzu --version
```

```text
pierzu 0.1.0
```

## Check a Rust project

The example is a small crate, `shop`:

```text
shop/
  Cargo.toml
  src/lib.rs
  src/orders.rs
  src/prices.rs
```

`src/orders.rs` has a function with many `if` statements and a function that calls `.unwrap()`:

```rust
pub fn first_item(order: &Order) -> u32 {
    *order.items.first().unwrap()
}
```

Go to the project folder. Run `pierzu check` with the folder to analyze:

```sh
pierzu check .
```

```text
src/orders.rs  health 88/100
   7  warning  cognitive_complexity   orders::shipping_cost
      cognitive complexity 23 (threshold 15)
   7  warning  cyclomatic_complexity  orders::shipping_cost
      cyclomatic complexity 11 (threshold 10)
  13  warning  nesting_depth          orders::shipping_cost
      nesting depth 5 (threshold 4)
  36  warning  panicking_shortcuts    orders::first_item
      `.unwrap()` panics on `None` / `Err`

src/prices.rs  health 91/100
   1  warning  lint_suppressions      prices
      `dead_code` is switched off
   6  warning  exact_clones           prices::total_with_tax
      exact clone of src/prices.rs:20 prices::total_with_vat; group size 2 (threshold 2)
  20  warning  exact_clones           prices::total_with_vat
      exact clone of src/prices.rs:6 prices::total_with_tax; group size 2 (threshold 2)

----------------------------------------
health    89/100
findings  7 (0 errors, 7 warnings, 0 info)
files     3
measured  100% of the code lines
```

Pierzu found 7 problems. The project health is 89 of 100.
[Reading the report](reading-the-report.md) explains each part.

## Check a C++ project

Pierzu uses the same command for C++. The example `geometry/src/shapes.cpp` has a complex function, a call to
`std::abort()`, a `TODO` comment and an empty `catch` block:

```cpp
double ratio(int width, int height) {
    try {
        return static_cast<double>(width) / height;
    } catch (...) {
    }
    return 0;
}
```

```sh
pierzu check .
```

```text
src/shapes.cpp  health 78/100
   6  error    cognitive_complexity   geo::classify
      cognitive complexity 26 (threshold 25)
   6  warning  cyclomatic_complexity  geo::classify
      cyclomatic complexity 10 (threshold 10)
  19  warning  nesting_depth          geo::classify
      nesting depth 5 (threshold 4)
  31  warning  panicking_shortcuts    geo::area
      the call ends the program
  33  info     stubs                  geo::area
      marker comment (TODO, FIXME, XXX, HACK)
  40  warning  swallowed_errors       geo::ratio
      an empty `catch` swallows the exception

----------------------------------------
health    78/100
findings  6 (1 error, 4 warnings, 1 info)
files     1
measured  100% of the code lines
```

C++ unit names use the namespace and the class, for example `geo::classify`.

## Which files Pierzu reads

- Rust: `.rs` files.
- C++: `.cpp .cc .cxx .c++ .hpp .hh .hxx .h++ .h .ipp .inl .tpp .cppm .ixx`. Pierzu reads `.h` files as C++.

Pierzu does not read these files:

- files that your `.gitignore` files ignore,
- hidden files and folders,
- the `target/` folder and other Cargo build folders,
- files with `@generated` in their first 5 lines,
- paths in the `ignore` list of `pierzu.toml` (see [Configuration](configuration.md)).

## Check one file or one folder

Give a file or a folder in place of `.`:

```sh
pierzu check src/orders.rs
pierzu check src
```

File paths in the report are always relative to the root of the git repository. The unit names do not change.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Pierzu did the check, the health is not below `--min-health`, and the measured share is not below `--min-coverage`. Without `--min-health` or `--min-coverage`, the findings do not change the exit code. |
| `1` | The health is below `--min-health`, or the measured share is below `--min-coverage`. With `--changed-since`, also: the change adds or makes worse a finding with severity `Warning` or `Error`, or adds code that Pierzu cannot read outside test files. |
| `2` | Pierzu could not do the check: a bad argument, a bad `pierzu.toml`, or no files to analyze. |
| `3` | Only with `--changed-since`: a change needs a person. See [Checking a change](checking-a-change.md). |

Examples of exit code `2`:

```sh
pierzu check missing
```

```text
pierzu: missing: The system cannot find the file specified. (os error 2)
```

```sh
pierzu check empty
```

```text
pierzu: empty: no Rust or C++ files to analyze
```

## Get help

```sh
pierzu check --help
```

```text
Analyze the files under a path and print the findings

Usage: pierzu.exe check [OPTIONS] <PATH>

Arguments:
  <PATH>  A folder or a single file

Options:
      --format <FORMAT>            [default: text] [possible values: text, json, sarif]
      --min-health <SCORE>         Exit with code 1 when the health of the analyzed code (of the whole project with --changed-since) is below this score, 1 to 100
      --min-coverage <PERCENT>     Exit with code 1 when Pierzu measured less than this share of the code lines of the analyzed files (of the whole project with --changed-since), 1 to 100 percent
      --changed-since <REFERENCE>  Report only what the working tree makes new or worse since the last commit in common with this branch, tag or full commit id: exit code 1 when there is something, 3 when a change needs a person (a new pierzu-ignore or switched-off lint, a skipped or removed test, a test with fewer assertions, an expected value of a test changed with the production code, a changed pierzu.toml, code that is no longer analyzed or became test code). Runs git: only for repositories you trust
  -h, --help                       Print help
```

This output is from Windows, so the program name is `pierzu.exe`. On Linux and macOS, it is `pierzu`.

## Next steps

- [Reading the report](reading-the-report.md)
- [Checking a change](checking-a-change.md)
- [Using Pierzu with Claude Code](using-with-claude-code.md)
- [Known limits](known-limits.md)
- [Continuous integration](continuous-integration.md)

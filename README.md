<p align="center">
  <img src="docs/pierzy_logo.png" alt="Pierzu" width="360">
</p>

<p align="center">
  <a href="https://github.com/cenera-dev/pierzu-analyzer/actions/workflows/ci.yml"><img src="https://github.com/cenera-dev/pierzu-analyzer/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
</p>

# Pierzu

Pierzu is a code-health analyzer for Rust and C++. It reads your source files and finds code that is hard to
change: complex functions, long files, copied code, `.unwrap()` calls, switched-off lints and more. It gives each
file and the project a health score from 1 to 100.

Use this version on your own computer and on projects that you trust. Do not use it to decide if a pull request can be
merged. Pierzu keeps no state: each run reads the code and reports everything that it finds. Read [Known limits](docs/known-limits.md).

## Install

You need Rust and git. Run this command in a copy of this repository:

```sh
cargo install --path crates/pierzu-cli
```

The command installs the `pierzu` program. Make sure that it works:

```sh
pierzu --version
```

```text
pierzu 0.1.0
```

## Quick start (5 minutes)

The examples use a small Rust crate, `shop`. It has a complex function, an `.unwrap()`, an `#[allow]` and two
copied functions.

### 1. Check a project

Go to the project folder. Run `pierzu check` on it:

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

### 2. Read the output

Pierzu groups the findings by file. `src/orders.rs  health 88/100` is the file and its health. Under it, each finding
has a row and a message:

- `7` is the line of the problem.
- `warning` is the severity: `info`, `warning` or `error`.
- `cyclomatic_complexity` is the metric. [Metrics](docs/metrics.md) tells what each metric measures.
- `orders::shipping_cost` is the function (or the file) with the problem.
- The line below the row tells what Pierzu found.

After the findings, the summary shows the project health, the number of findings and files, and how much of the code
Pierzu measured. In a terminal, Pierzu shows the severities and the health in colour.
[Reading the report](docs/reading-the-report.md) explains every part.

### 3. Find the worst problems first

Start with the `Error` findings and the files with a low health. Fix a finding. Then run `pierzu check .` again.

## Documentation

| Page | Task |
|---|---|
| [Getting started](docs/getting-started.md) | Install Pierzu and check your first project. |
| [Reading the report](docs/reading-the-report.md) | Understand the text output and the JSON output. |
| [Configuration](docs/configuration.md) | Change thresholds, switch off metrics, ignore files (`pierzu.toml`). |
| [Suppressing findings](docs/suppressing-findings.md) | Accept one finding in the code with `// pierzu-ignore`. |
| [Continuous integration](docs/continuous-integration.md) | Keep a Pierzu report for each push in GitHub Actions. |
| [Metrics](docs/metrics.md) | What each metric measures, with examples and thresholds. |
| [Known limits](docs/known-limits.md) | What this version cannot do yet. |
| [Health score](docs/health-score.md) | How Pierzu calculates the 1–100 score. |

## Work on Pierzu

Run the checks of every change:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -q -p pierzu-cli -- check .
```

Fuzz the reading, the metrics and the comparison for one hour. The command changes the fixtures at random. It stops
after five inputs that make Pierzu panic, and writes each of them to `target/tmp/fuzz-failures/`. If the process stops,
`last-input` and `last-case` in that folder are the input that stopped it. `cargo test` runs 40 short cases of it.

```sh
cargo run --release -p pierzu-harness -- fuzz --seconds 3600
```

```text
134 cases from 367 seeds in 5.0073711s
```

The exit code is `1` when an input makes Pierzu panic. Add `--seeds <folder>` to also change the Rust and C++ files of
that folder. Add `--first-seed <N>` to start at another seed.

Check the time budget on a generated C++ project of 1,000 files. A check of the whole project must take 5 seconds or
less. A check with `--changed-since` must take at most two times the time of the whole check, and one second more. The
command builds Pierzu in release mode and takes the median of 3 runs:

```sh
cargo run -p pierzu-harness -- time-budget
```

```text
1000 files: whole project 625.418ms, change 1.689255s (median of 3 runs)
```

The exit code is `1` when a check is over its budget.

Build the release binary. The script writes `pierzu.exe` (`pierzu` on Linux and macOS), its SHA-256 checksum and a copy
of `CHANGELOG.md` to `dist/<version>/`. It does not tag, push or install:

```sh
python tools/build_release.py
```

The script needs Python 3.11 or later. Add `--jobs 2` to use less memory. The script stops if `dist/<version>/` already exists.

## License

See [LICENSE](LICENSE).

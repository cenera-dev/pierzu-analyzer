<p align="center">
  <img src="docs/pierzy_logo.png" alt="Pierzu" width="360">
</p>

# Pierzu

Pierzu is a code-health analyzer for Rust and C++. It reads your source files and finds code that is hard to
change: complex functions, long files, copied code, `.unwrap()` calls, switched-off lints and more. It gives each
file and the project a health score from 1 to 100. It can fail a pull request when the change adds new findings,
and it accepts the findings that you already have.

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
src/orders.rs:7: Warning CX-01 orders::shipping_cost: cyclomatic complexity 11 (threshold 10)
src/orders.rs:7: Warning CX-02 orders::shipping_cost: cognitive complexity 23 (threshold 15)
src/orders.rs:13: Warning CX-03 orders::shipping_cost: nesting depth 5 (threshold 4)
src/orders.rs:36: Warning ER-02 orders::first_item: `.unwrap()` panics on `None` / `Err`
src/prices.rs:1: Warning EH-02 prices: `dead_code` is switched off
src/prices.rs:6: Warning DU-01 prices::total_with_tax: exact clone of src/prices.rs:20 prices::total_with_vat; group size 2 (threshold 2)
src/prices.rs:20: Warning DU-01 prices::total_with_vat: exact clone of src/prices.rs:6 prices::total_with_tax; group size 2 (threshold 2)
src/orders.rs: health 88/100
src/prices.rs: health 91/100
7 findings (0 errors, 7 warnings, 0 info) in 3 files
health 89/100
```

### 2. Read the output

Each finding is one line: `file:line: Severity METRIC unit: message`.

- `src/orders.rs:7` is the location of the problem.
- `Warning` is the severity: `Info`, `Warning` or `Error`.
- `CX-01` is the metric. [Metrics](docs/metrics.md) tells what each metric measures.
- `orders::shipping_cost` is the function (or the file) with the problem.

After the findings, Pierzu shows each file with a health below 100, a summary and the project health.
[Reading the report](docs/reading-the-report.md) explains every line.

### 3. Accept the findings that you have now

Old code often has many findings. You do not have to fix them all now. Write a baseline:

```sh
pierzu baseline .
```

```text
wrote 7 entries in .pierzu/baseline.json
```

Commit `.pierzu/baseline.json`. Now `pierzu check` compares the findings with the baseline:

```text
...
health 89/100
ratchet: 0 new, 0 worse, 0 improved, 0 fixed
ratchet passed
```

### 4. Fail a pull request on new findings

A developer adds a function with a second `.unwrap()` on the branch `last-item`. Check the branch:

```sh
pierzu check .
```

```text
src/orders.rs:7: Warning CX-01 orders::shipping_cost: cyclomatic complexity 11 (threshold 10)
src/orders.rs:7: Warning CX-02 orders::shipping_cost: cognitive complexity 23 (threshold 15)
src/orders.rs:13: Warning CX-03 orders::shipping_cost: nesting depth 5 (threshold 4)
src/orders.rs:36: Warning ER-02 orders::first_item: `.unwrap()` panics on `None` / `Err`
src/orders.rs:40: Warning ER-02 orders::last_item: `.unwrap()` panics on `None` / `Err`
src/prices.rs:1: Warning EH-02 prices: `dead_code` is switched off
src/prices.rs:6: Warning DU-01 prices::total_with_tax: exact clone of src/prices.rs:20 prices::total_with_vat; group size 2 (threshold 2)
src/prices.rs:20: Warning DU-01 prices::total_with_vat: exact clone of src/prices.rs:6 prices::total_with_tax; group size 2 (threshold 2)
src/orders.rs: health 85/100
src/prices.rs: health 91/100
8 findings (0 errors, 8 warnings, 0 info) in 3 files
health 88/100
ratchet: 1 new, 0 worse, 0 improved, 0 fixed
  new: src/orders.rs:40 ER-02 orders::last_item: 1
ratchet failed
```

The exit code is `1`. Your CI job fails. The old findings are in the baseline, so they do not fail. Only the new
`.unwrap()` fails.

To run this check in GitHub Actions, read [Continuous integration](docs/continuous-integration.md).

## Documentation

| Page | Task |
|---|---|
| [Getting started](docs/getting-started.md) | Install Pierzu and check your first project. |
| [Reading the report](docs/reading-the-report.md) | Understand the text output and the JSON output. |
| [Configuration](docs/configuration.md) | Change thresholds, switch off metrics, ignore files (`pierzu.toml`). |
| [Suppressing findings](docs/suppressing-findings.md) | Accept one finding in the code with `// pierzu-ignore`. |
| [Baseline and ratchet](docs/baseline-and-ratchet.md) | Accept old findings and fail only on new or worse ones. |
| [Continuous integration](docs/continuous-integration.md) | Run Pierzu on every pull request in GitHub Actions. |
| [Metrics](docs/metrics.md) | What each metric measures, with examples and thresholds. |
| [Health score](docs/health-score.md) | How Pierzu calculates the 1–100 score. |

## License

See [LICENSE](LICENSE).

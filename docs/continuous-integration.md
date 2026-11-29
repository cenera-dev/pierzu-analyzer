# Continuous integration

This page shows how to run Pierzu on each pull request in GitHub Actions. The job fails when the pull request adds
new findings or makes findings worse.

## Before you start

Do these steps one time:

1. Install Pierzu on your computer (see [Getting started](getting-started.md)).
2. Write a baseline in the root of your repository:

   ```sh
   pierzu baseline .
   ```

3. Commit `.pierzu/baseline.json` to your main branch.

The baseline is necessary. Without it, Pierzu has nothing to compare with: the job shows the findings but never fails
because of them.

Pierzu compares the full project with the baseline. If a finding on your main branch is not in the baseline, every pull
request fails until you fix or accept that finding.

## The workflow

Add this file to your repository as `.github/workflows/code-health.yml`:

```yaml
name: Code health

on:
  pull_request:
  push:
    branches: [main]

permissions:
  contents: read

jobs:
  pierzu:
    name: Pierzu
    runs-on: ubuntu-latest
    timeout-minutes: 20
    steps:
      - uses: actions/checkout@v7

      - name: Install Pierzu
        run: cargo install --locked --git https://github.com/xurdegarpal/pierzu-analyzer pierzu-cli

      - name: Check the pull request
        run: pierzu check .
```

What each step does:

| Step | Purpose |
|---|---|
| `actions/checkout` | Gets the code and the committed baseline. Pierzu does not need the git history. |
| `Install Pierzu` | Builds and installs the `pierzu` program. The runner has Rust already. |
| `Check the pull request` | Compares the code with the baseline. The exit code `1` fails the job. |

## What the job shows

The output of the job is the same as on your computer. Example: a pull request adds a function with `.unwrap()`:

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

The job fails with exit code `1`. Find the lines after `ratchet:` to see what failed.

The exit codes are:

| Code | Job | Meaning |
|---|---|---|
| `0` | passes | No new or worse findings. |
| `1` | fails | New or worse findings. Fix them, or accept them (see below). |
| `2` | fails | Pierzu could not do the check, for example a bad `pierzu.toml`. Read the message that starts with `pierzu:`. |

## When the job fails

Do one of these:

- **Fix the code.** This is the best solution.
- **Suppress one finding** with a reason, when the code is correct. See [Suppressing findings](suppressing-findings.md).
- **Accept the findings.** Run `pierzu baseline .` on the branch and commit `.pierzu/baseline.json`. The reviewer
  sees the new entries in the pull request.

After a pull request that fixes findings, run `pierzu baseline . --prune` and commit the smaller baseline.

## Use the JSON report in CI

To keep the report as a file, write it as JSON. Then upload it as an artifact:

```yaml
      - name: Check the pull request
        run: pierzu check . --format json > pierzu-report.json

      - name: Keep the report
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: pierzu-report
          path: pierzu-report.json
```

The exit code does not change with `--format json`. [Reading the report](reading-the-report.md#json-report) explains
the fields.

# Continuous integration

This page shows how to keep a Pierzu report for each push to your main branch in GitHub Actions.

Use Pierzu in CI only on code that you trust. Do not run it on pull requests from people that you do not know. Do not
use it to decide if a pull request can be merged. [Known limits](known-limits.md) tells why.

## The workflow

Add this file to your repository as `.github/workflows/code-health.yml`:

```yaml
name: Code health

on:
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

      - name: Write the report
        run: pierzu check . --format json > pierzu-report.json

      - name: Keep the report
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: pierzu-report
          path: pierzu-report.json
```

What each step does:

| Step | Purpose |
|---|---|
| `actions/checkout` | Gets the code. Pierzu does not need the git history. |
| `Install Pierzu` | Builds and installs the `pierzu` program. The runner has Rust already. |
| `Write the report` | Writes the findings and the health score as JSON. Findings do not fail the job. |
| `Keep the report` | Adds the file to the results of the job. |

[Reading the report](reading-the-report.md#json-report) explains the fields.

## Show the findings in GitHub code scanning

GitHub code scanning reads SARIF. Pierzu writes it with `--format sarif`. Add this job to the workflow:

```yaml
  pierzu-sarif:
    name: Pierzu code scanning
    runs-on: ubuntu-latest
    permissions:
      security-events: write
      contents: read
      actions: read
    steps:
      - uses: actions/checkout@v7

      - name: Install Pierzu
        run: cargo install --locked --git https://github.com/xurdegarpal/pierzu-analyzer pierzu-cli

      - name: Write the SARIF report
        run: pierzu check . --format sarif > pierzu.sarif

      - name: Upload the report
        if: always()
        uses: github/codeql-action/upload-sarif@v4
        with:
          sarif_file: pierzu.sarif
          category: pierzu
```

A public repository does not need `actions: read`. A private repository needs it.

GitHub shows each finding as an alert on its file and line. The message of the alert ends with the hint of the finding.
Severity `Info` becomes `note`, `Warning` becomes `warning`, and `Error` becomes `error`. GitHub takes at most 25,000
results in one report. When there are more, Pierzu keeps the most severe and writes a warning to the error output.

### Show only what a pull request makes new

With `--changed-since`, the SARIF report has only the new and worse findings. Each change that needs a person is an
`error` of its own rule, for example `needs_human/pierzu_ignore`.

Run this report only on pull requests, and give it its own category. GitHub replaces all the alerts of a category with
each upload. Thus a report of a change in the category `pierzu` closes the alerts of the full report.

Add `pull_request:` to the `on:` list of the workflow, then add this job:

```yaml
  pierzu-changes:
    name: Pierzu changes
    if: github.event_name == 'pull_request'
    runs-on: ubuntu-latest
    permissions:
      security-events: write
      contents: read
      actions: read
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0

      - name: Install Pierzu
        run: cargo install --locked --git https://github.com/xurdegarpal/pierzu-analyzer pierzu-cli

      - name: Write the SARIF report of the change
        run: pierzu check . --changed-since origin/${{ github.base_ref }} --format sarif > pierzu.sarif

      - name: Upload the report
        if: always()
        uses: github/codeql-action/upload-sarif@v4
        with:
          sarif_file: pierzu.sarif
          category: pierzu-changes
```

The check step gives exit code `1` for a new or worse finding that fails, and `3` for a change that needs a person. Then
the job fails. `if: always()` makes the job upload the report also then.

## Fail the job when the health is low

Add `--min-health` with a score from 1 to 100:

```sh
pierzu check . --min-health 90
```

```text
src/orders.rs  health 88/100
   7  warning  cognitive_complexity   orders::shipping_cost
      cognitive complexity 23 (threshold 15)
...
----------------------------------------
health    89/100
findings  7 (0 errors, 7 warnings, 0 info)
files     3
measured  100% of the code lines
pierzu: health 89/100 is below the minimum 90
```

The report is complete, and the exit code is `1`. Pierzu writes the last line to the error output, so the JSON report stays
correct.

Code that Pierzu cannot read does not lower the health. Use `--min-coverage` for that code.

## Fail the job when Pierzu cannot read the code

Add `--min-coverage` with a percent from 1 to 100. Example: a C++ header uses an export macro that Pierzu does not know.

```sh
pierzu check . --min-coverage 90
```

```text
include/api.hpp
  3  info  unreadable_code  api.hpp
     code the parser cannot read (first at line 3); Pierzu did not measure all the code around it

----------------------------------------
health    100/100
findings  1 (0 errors, 0 warnings, 1 info)
files     1
measured  14.2% of the code lines (6 of 7 not read)
pierzu: measured 14.2% of the code lines, below the minimum 90
```

The health is 100, but the exit code is `1`. Pierzu compares the exact share, not the rounded one. Use
`--min-coverage 100` to fail on every line that Pierzu cannot read. Files that `ignore` in `pierzu.toml` leaves out do
not count. You can use `--min-health` and `--min-coverage` together. Pierzu tells each minimum that fails.

## Check your own branch before you merge

Use this only for branches of people that you trust. Get the full history, because Pierzu needs the commit in common:

```yaml
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0

      - name: Check the change
        run: pierzu check . --changed-since origin/main
```

The job fails with exit code `1` when the branch adds a finding. It fails with exit code `3` when a change needs a person,
for example a new `pierzu-ignore` comment. A reviewer then reads the `review` rows of the report and decides.
[Checking a change](checking-a-change.md) shows the output.

## When the job fails

Pierzu gives exit code `1` when the health is below `--min-health`, or the measured share is below `--min-coverage`.

With `--changed-since`, Pierzu gives exit code `1` for a new or worse finding and `3` for a change that needs a person.

Pierzu gives exit code `2` when it cannot do the check, for example for a bad `pierzu.toml`. Read the message that
starts with `pierzu:`. For a bad argument, for example `--min-health 0`, the message starts with `error:`.

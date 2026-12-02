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

## Fail the job when the health is low

Add `--min-health` with a score from 1 to 100:

```sh
pierzu check . --min-health 90
```

```text
src/orders.rs:7: Warning cognitive_complexity orders::shipping_cost: cognitive complexity 23 (threshold 15)
...
health 89/100
pierzu: health 89/100 is below the minimum 90
```

The report is complete, and the exit code is `1`. Pierzu writes the last line to the error output, so the JSON report stays
correct.

Code that Pierzu cannot read does not lower the health. Look for `unreadable_code` and for the warnings about files that
Pierzu cannot read.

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
for example a new `pierzu-ignore` comment. A reviewer then reads the lines with `needs a human` and decides.
[Checking a change](checking-a-change.md) shows the output.

## When the job fails

Pierzu gives exit code `1` when the health is below `--min-health`.

With `--changed-since`, Pierzu gives exit code `1` for a new or worse finding and `3` for a change that needs a person.

Pierzu gives exit code `2` when it cannot do the check, for example for a bad `pierzu.toml`. Read the message that
starts with `pierzu:`. For a bad argument, for example `--min-health 0`, the message starts with `error:`.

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
| `Write the report` | Writes the findings and the health score as JSON. Without a baseline, findings do not fail the job. |
| `Keep the report` | Adds the file to the results of the job. |

[Reading the report](reading-the-report.md#json-report) explains the fields.

## When the job fails

Pierzu gives exit code `2` when it cannot do the check, for example for a bad `pierzu.toml`. Read the message that
starts with `pierzu:`.

If your repository has a `.pierzu/baseline.json`, exit code `1` also fails the job. The baseline is experimental. See
[Baseline and ratchet](baseline-and-ratchet.md).

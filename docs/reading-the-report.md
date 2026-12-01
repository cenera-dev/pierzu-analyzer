# Reading the report

This page explains the output of `pierzu check`. Pierzu writes the report in one of two formats:

- text (the default), for people,
- JSON (`--format json`), for scripts, CI and agents.

Pierzu writes the report on standard output. It writes warnings and errors on standard error.

## Text report

The example project is `shop` (see [Getting started](getting-started.md)):

```sh
pierzu check .
```

```text
src/orders.rs:7: Warning cognitive_complexity orders::shipping_cost: cognitive complexity 23 (threshold 15)
src/orders.rs:7: Warning cyclomatic_complexity orders::shipping_cost: cyclomatic complexity 11 (threshold 10)
src/orders.rs:13: Warning nesting_depth orders::shipping_cost: nesting depth 5 (threshold 4)
src/orders.rs:36: Warning panicking_shortcuts orders::first_item: `.unwrap()` panics on `None` / `Err`
src/prices.rs:1: Warning lint_suppressions prices: `dead_code` is switched off
src/prices.rs:6: Warning exact_clones prices::total_with_tax: exact clone of src/prices.rs:20 prices::total_with_vat; group size 2 (threshold 2)
src/prices.rs:20: Warning exact_clones prices::total_with_vat: exact clone of src/prices.rs:6 prices::total_with_tax; group size 2 (threshold 2)
src/orders.rs: health 88/100
src/prices.rs: health 91/100
7 findings (0 errors, 7 warnings, 0 info) in 3 files
health 89/100
```

The report has these parts, in this order.

### 1. Findings

One line for each finding:

```text
src/orders.rs:7: Warning cyclomatic_complexity orders::shipping_cost: cyclomatic complexity 11 (threshold 10)
└─── file ──┘ │  └─────┘ └────── metric ─────┘ └─────── unit ──────┘  └────────────── message ──────────────┘
              line severity
```

| Part | Meaning |
|---|---|
| file | The path relative to the root of the git repository. Outside a repository, the path is relative to the analyzed folder. |
| line | The line to look at. For a function, this is the line of its name. |
| severity | `Info`, `Warning` or `Error`. See [Severities](#severities). |
| metric | The name of the metric, for example `cyclomatic_complexity`. See [Metrics](metrics.md). |
| unit | The function or the file with the problem. |
| message | What Pierzu found. A value metric also shows the threshold that the value reached. |

The findings are sorted by file, then by line. Two runs on the same code give the same report.

**Unit names.** A function has a qualified name:

- Rust: the module path, the type and the function, for example `orders::shipping_cost` or
  `parser::Parser::parse_expr`. A trait implementation is written `parser::<Parser as Display>::fmt`.
- C++: the namespace, the class and the function, for example `geo::Rect::area`.

A finding for a whole file has the file as its unit. In Rust, this is the module path (`prices`).
In C++, this is the file name (`rules.cpp`).

When two functions in one file have the same name, the second one gets `#2`, the third one `#3`, and so on.

### 2. File health

```text
src/orders.rs: health 88/100
src/prices.rs: health 91/100
```

Pierzu shows only the files with a health below 100. [Health score](health-score.md) tells how Pierzu calculates it.

### 3. Summary

```text
7 findings (0 errors, 7 warnings, 0 info) in 3 files
```

The number of findings for each severity, and the number of analyzed files.

When `// pierzu-ignore` comments suppress findings, Pierzu adds a line:

```text
1 finding suppressed
```

See [Suppressing findings](suppressing-findings.md).

### 4. Project health

```text
health 89/100
```

### 5. Ratchet

When there is a baseline, the report ends with the ratchet result:

```text
ratchet (experimental): 1 new, 1 worse, 0 improved, 0 fixed
  new: src/orders.rs:40 panicking_shortcuts orders::last_item: 1
  worse: src/orders.rs:7 cyclomatic_complexity orders::shipping_cost: 11 -> 12
ratchet failed
```

[Baseline and ratchet](baseline-and-ratchet.md) explains each word.

## Severities

| Severity | Meaning | Cost in the health score | Can fail the ratchet |
|---|---|---|---|
| `Error` | A serious problem. Fix it first. | 10 | Yes |
| `Warning` | A problem that makes the code harder to change. | 3 | Yes |
| `Info` | A hint. It can be correct code. | 0 | No |

A value metric gives a `Warning` when the value is equal to or more than the `warn` threshold. It gives an `Error`
when the value is equal to or more than the `error` threshold. For example, cyclomatic complexity 10 with the
default `warn = 10` is a `Warning`.

## Special findings

| Name | Severity | Meaning |
|---|---|---|
| `unreadable_code` | Info | The parser cannot read some of the code in the file. Pierzu does not measure all the code around it. |
| `suppression_problem` | Warning or Info | A `// pierzu-ignore` comment has a problem. See [Suppressing findings](suppressing-findings.md). |

Example of `unreadable_code` for a C++ file with a missing `)`:

```cpp
int broken( {
    return 0;
}
```

```text
broken.cpp:1: Info unreadable_code broken.cpp: code the parser cannot read (first at line 1); Pierzu did not measure all the code around it
```

[Metrics](metrics.md#unreadable_code) tells what Pierzu does not measure. Fix the code, then run the check again.

Example for a correct C++ file with a space after `#define ENABLED`:

```text
hidden.cpp:1: Info unreadable_code hidden.cpp: the parser joins this preprocessor line with the code below it; Pierzu did not measure all of that code
```

Delete the space, then run the check again.

## JSON report

Use `--format json` to get the same report as JSON:

```sh
pierzu check . --format json
```

```json
{
  "version": 7,
  "tool_version": "0.1.0",
  "summary": {
    "files": 3,
    "findings": 7,
    "errors": 0,
    "warnings": 7,
    "info": 0,
    "suppressed": 0,
    "score": 89
  },
  "findings": [
    {
      "metric": "cyclomatic_complexity",
      "metric_version": 1,
      "file": "src/orders.rs",
      "line": 7,
      "unit": "orders::shipping_cost",
      "value": 11.0,
      "threshold": 10.0,
      "severity": "Warning",
      "message": "cyclomatic complexity 11 (threshold 10)",
      "fingerprint": "a895666a8d1eba4477c66598bf970c3de5053e8e"
    },
    {
      "metric": "panicking_shortcuts",
      "metric_version": 1,
      "file": "src/orders.rs",
      "line": 36,
      "unit": "orders::first_item",
      "value": 1.0,
      "threshold": null,
      "severity": "Warning",
      "message": "`.unwrap()` panics on `None` / `Err`",
      "fingerprint": "50543e9aef8804453ba513d75192ff4be8d2debe"
    }
  ],
  "files": [
    {
      "file": "src/lib.rs",
      "lines_of_code": 2,
      "score": 100
    },
    {
      "file": "src/orders.rs",
      "lines_of_code": 35,
      "score": 88
    },
    {
      "file": "src/prices.rs",
      "lines_of_code": 30,
      "score": 91
    }
  ],
  "skipped": [],
  "ratchet": null
}
```

This example shows 2 of the 7 findings. The real output lists all of them.

### Top-level fields

| Field | Type | Meaning |
|---|---|---|
| `version` | number | The version of the JSON report. It is `7` now. It changes when the shape or the metric names change. |
| `tool_version` | string | The Pierzu version. |
| `summary` | object | The totals. See below. |
| `findings` | array | One object for each finding, sorted as in the text report. |
| `files` | array | Every analyzed file (also files with health 100). |
| `skipped` | array of strings | Files or folders that Pierzu could not read. When it is not empty, the result is not complete. |
| `ratchet` | object or `null` | The ratchet result. `null` when there is no baseline. |

### `summary`

| Field | Meaning |
|---|---|
| `files` | The number of analyzed files. |
| `findings` | The number of findings. |
| `errors`, `warnings`, `info` | The number of findings for each severity. |
| `suppressed` | The number of findings that `// pierzu-ignore` comments suppressed. |
| `score` | The project health, 1 to 100. |

### `findings[]`

| Field | Meaning |
|---|---|
| `metric` | The metric name, for example `cyclomatic_complexity`. |
| `metric_version` | The version of the metric's counting rules. |
| `file` | The path relative to the repository root, with `/`. |
| `line` | The line, starting at 1. |
| `unit` | The qualified name of the function, or the file unit. |
| `value` | The measured value. It is `1.0` for a rule that only finds something (for example `.unwrap()`). |
| `threshold` | The threshold that the value reached, or `null` for a rule without thresholds. |
| `severity` | `"Info"`, `"Warning"` or `"Error"`. |
| `message` | The same message as in the text report. |
| `fingerprint` | A stable ID of the finding. It does not include the line number, so it stays the same when you add lines above. The baseline uses it. |

### `files[]`

| Field | Meaning |
|---|---|
| `file` | The path relative to the repository root. |
| `lines_of_code` | The lines of production code: lines with code, without blank lines, comments and test code. |
| `score` | The health of the file, 1 to 100. |

### `ratchet`

Example from a branch that adds one `.unwrap()`:

```json
  "ratchet": {
    "passed": false,
    "new": [
      {
        "fingerprint": "93720ea9cbe7d9dc60fadd772055a9aa4acca758",
        "metric": "panicking_shortcuts",
        "file": "src/orders.rs",
        "line": 40,
        "unit": "orders::last_item",
        "value": 1.0,
        "baseline_value": null,
        "fails": true
      }
    ],
    "worse": [],
    "improved": [],
    "fixed": [],
    "version_changes": []
  }
```

| Field | Meaning |
|---|---|
| `passed` | `false` when the ratchet failed. Then the exit code is `1`. |
| `new` | Findings that are not in the baseline. |
| `worse` | Findings with a higher value than in the baseline. |
| `improved` | Findings with a lower value than in the baseline. They never fail. |
| `fixed` | Baseline entries without a finding now. They never fail. These have no `line` and no `baseline_value`. |
| `version_changes` | Metrics whose version is not the same as in the baseline. Their findings never fail. |

Each item in `new`, `worse` and `improved` has:

| Field | Meaning |
|---|---|
| `fingerprint`, `metric`, `file`, `line`, `unit`, `value` | As in `findings[]`. |
| `baseline_value` | The value in the baseline, or `null` for a new finding. |
| `fails` | `true` when this item makes the ratchet fail. |

## Use the JSON report in a script

Example: show the findings with severity `Error`. This example uses `jq`:

```sh
pierzu check . --format json | jq -r '.findings[] | select(.severity == "Error") | "\(.file):\(.line) \(.message)"'
```

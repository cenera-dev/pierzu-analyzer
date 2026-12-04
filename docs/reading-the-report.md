# Reading the report

This page explains the output of `pierzu check`. Pierzu writes the report in one of three formats:

- text (the default), for people,
- JSON (`--format json`), for scripts, CI and agents,
- SARIF 2.1.0 (`--format sarif`), for GitHub code scanning. See
  [Continuous integration](continuous-integration.md#show-the-findings-in-github-code-scanning).

Pierzu writes the report on standard output. It writes warnings and errors on standard error.

## Text report

The example project is `shop` (see [Getting started](getting-started.md)):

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

The report has these parts, in this order.

### 1. Findings

Pierzu groups the findings by file. The first line of a group is the file:

```text
src/orders.rs  health 88/100
```

The path is relative to the root of the git repository. Outside a repository, the path is relative to the analyzed
folder. The health of the file is there only when it is below 100. [Health score](health-score.md) tells how Pierzu
calculates it.

Under the file, each finding has a row and a message:

```text
   7  warning  cyclomatic_complexity  orders::shipping_cost
      cyclomatic complexity 11 (threshold 10)
```

| Part | Meaning |
|---|---|
| line | The line to look at. For a function, this is the line of its name. |
| severity | `info`, `warning` or `error`. See [Severities](#severities). |
| metric | The name of the metric, for example `cyclomatic_complexity`. See [Metrics](metrics.md). |
| unit | The function or the file with the problem. |
| message | The line below the row: what Pierzu found. A value metric also shows the threshold that the value reached. |

The files are sorted by path, and the findings of a file by line. Two runs on the same code give the same report.

**Unit names.** A function has a qualified name:

- Rust: the module path, the type and the function, for example `orders::shipping_cost` or
  `parser::Parser::parse_expr`. A trait implementation is written `parser::<Parser as Display>::fmt`.
- C++: the namespace, the class and the function, for example `geo::Rect::area`.

A finding for a whole file has the file as its unit. In Rust, this is the module path (`prices`).
In C++, this is the file name (`rules.cpp`).

When two functions in one file have the same name, the second one gets `#2`, the third one `#3`, and so on.

### 2. Summary

A line of dashes separates the findings from the summary. Each row of the summary has a name and a value:

```text
health    89/100
findings  7 (0 errors, 7 warnings, 0 info)
files     3
```

| Row | Meaning |
|---|---|
| `health` | The health of the project, 1 to 100. See [Health score](health-score.md). |
| `findings` | The number of findings, and the number for each severity. |
| `files` | The number of analyzed files. |

When `// pierzu-ignore` comments suppress findings, the `findings` row tells how many:

```text
findings  7 (0 errors, 7 warnings, 0 info), 1 suppressed
```

See [Suppressing findings](suppressing-findings.md). When the project has no finding, the report is only the summary.

### 3. Colour

In a terminal, Pierzu shows the severity, the health and the totals in colour. When you send the report to a file or to
another program, Pierzu writes no colour. Use `--color` to change this:

```sh
pierzu check . --color always
```

| Value | Colour |
|---|---|
| `auto` | The default. Colour only in a terminal. Pierzu also obeys the `NO_COLOR` and `CLICOLOR_FORCE` environment variables. |
| `always` | Colour also in a file or a CI log. |
| `never` | No colour. |

The JSON and SARIF reports never have colour.

### 4. Measured code and settings

```text
measured  100% of the code lines
```

The `measured` row tells how much of the code Pierzu measured. Pierzu counts the code lines of the analyzed files, test
code too. A line is not measured when the parser cannot read it, and a function is not measured when it has such a
line. A file that Pierzu cannot read or parse counts as not measured. Example for a C++ header with an unknown export
macro:

```text
measured  14.2% of the code lines (6 of 7 not read)
```

Pierzu rounds the share down. It shows `100%` only when it measured every line. To fail a check below a share, use
[`--min-coverage`](continuous-integration.md#fail-the-job-when-pierzu-cannot-read-the-code).

When Pierzu finds C++ export macros, the `export macros` row names them:

```text
export macros  MYLIB_API
```

Pierzu reads these macros as blank space. See [Configuration](configuration.md#c-export-macros-that-pierzu-finds).

When `pierzu.toml` changes the result, the `pierzu.toml` row tells how:

```text
pierzu.toml  exact_clones switched off; panicking_shortcuts allowed in some files; 1 file or folder ignored
```

It lists the metrics that are off, the metrics that `allow_in` leaves out in some files, and the number of files and
folders that `ignore` leaves out. An ignored folder counts once. Files that are not Rust or C++ do not count. See
[Configuration](configuration.md).

## Severities

| Severity | Meaning | Cost in the health score |
|---|---|---|
| `Error` | A serious problem. Fix it first. | 10 |
| `Warning` | A problem that makes the code harder to change. | 3 |
| `Info` | A hint. It can be correct code. | 0 |

A value metric gives a `Warning` when the value is equal to or more than the `warn` threshold. It gives an `Error`
when the value is equal to or more than the `error` threshold. For example, cyclomatic complexity 10 with the
default `warn = 10` is a `Warning`.

The text report writes the severity in lower case (`warning`). The JSON report writes it as in the table (`"Warning"`).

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
broken.cpp
  1  info  unreadable_code  broken.cpp
     code the parser cannot read (first at line 1); Pierzu did not measure all the code around it
```

[Metrics](metrics.md#unreadable_code) tells what Pierzu does not measure. Fix the code, then run the check again.

Example for a correct C++ file with a space after `#define ENABLED`:

```text
hidden.cpp
  1  info  unreadable_code  hidden.cpp
     the parser joins this preprocessor line with the code below it; Pierzu did not measure all of that code
```

Delete the space, then run the check again.

## JSON report

Use `--format json` to get the same report as JSON:

```sh
pierzu check . --format json
```

```json
{
  "version": 14,
  "tool_version": "0.2.0",
  "summary": {
    "files": 3,
    "findings": 7,
    "errors": 0,
    "warnings": 7,
    "info": 0,
    "suppressed": 0,
    "score": 89,
    "measured": {
      "lines": 67,
      "measured_lines": 67,
      "share": 100.0
    },
    "configuration": {
      "switched_off": [],
      "allowed_in_some_files": [],
      "ignored": 0
    },
    "export_macros": []
  },
  "findings": [
    {
      "metric": "cyclomatic_complexity",
      "metric_version": 2,
      "file": "src/orders.rs",
      "line": 7,
      "unit": "orders::shipping_cost",
      "value": 11.0,
      "threshold": 10.0,
      "severity": "Warning",
      "message": "cyclomatic complexity 11 (threshold 10)",
      "fingerprint": "a895666a8d1eba4477c66598bf970c3de5053e8e",
      "hint": "Move a group of branches into its own function, or replace a long if/else chain with a table or a match."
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
      "fingerprint": "50543e9aef8804453ba513d75192ff4be8d2debe",
      "hint": "Return the error or handle it. Do not stop the program."
    }
  ],
  "files": [
    {
      "file": "src/lib.rs",
      "lines_of_code": 2,
      "code_lines": 2,
      "measured_lines": 2,
      "score": 100
    },
    {
      "file": "src/orders.rs",
      "lines_of_code": 35,
      "code_lines": 35,
      "measured_lines": 35,
      "score": 88
    },
    {
      "file": "src/prices.rs",
      "lines_of_code": 30,
      "code_lines": 30,
      "measured_lines": 30,
      "score": 91
    }
  ],
  "skipped": []
}
```

This example shows 2 of the 7 findings. The real output lists all of them.

### Top-level fields

| Field | Type | Meaning |
|---|---|---|
| `version` | number | The version of the JSON report. It is `14` now. It changes when the shape or the metric names change. |
| `tool_version` | string | The Pierzu version. |
| `summary` | object | The totals. See below. |
| `findings` | array | One object for each finding, sorted as in the text report. |
| `files` | array | Every analyzed file (also files with health 100). |
| `skipped` | array of strings | Files or folders that Pierzu could not read, and files over a [safety limit](known-limits.md#safety-limits). When it is not empty, the result is not complete. |

### `summary`

| Field | Meaning |
|---|---|
| `files` | The number of analyzed files. |
| `findings` | The number of findings. |
| `errors`, `warnings`, `info` | The number of findings for each severity. |
| `suppressed` | The number of findings that `// pierzu-ignore` comments suppressed. |
| `score` | The project health, 1 to 100. |
| `measured.lines` | The code lines of the analyzed files, test code included, and of the files that Pierzu could not read or parse or that are over a safety limit. |
| `measured.measured_lines` | The code lines that Pierzu measured. |
| `measured.share` | `measured_lines` as a percent of `lines`, rounded down to one decimal. |
| `configuration.switched_off` | The metrics that `pierzu.toml` switches off. |
| `configuration.allowed_in_some_files` | The metrics that `allow_in` leaves out in some files. |
| `configuration.ignored` | The number of Rust and C++ files and of folders that `ignore` leaves out. |
| `export_macros` | The C++ export macros that Pierzu found and read as blank space, in name order. It does not contain the names in `ignored_macros`. It is `[]` when there are none. |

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
| `fingerprint` | An ID of the finding. It does not include the line number, so it stays the same when you add lines above. It changes when you rename the function or move it to a different file, and for clones when the line endings change. |
| `hint` | One way to fix the finding, for a person or an agent, or `null` when there is none. With `--changed-since`, the text report shows it too, on a `hint:` line under the message. |

### `files[]`

| Field | Meaning |
|---|---|
| `file` | The path relative to the repository root. |
| `lines_of_code` | The lines of production code: lines with code, without blank lines, comments and test code. |
| `code_lines` | The lines with code, test code included. |
| `measured_lines` | The code lines that Pierzu measured. |
| `score` | The health of the file, 1 to 100. |

## The JSON report of a change

With `--changed-since`, the JSON report has other fields. [Checking a change](checking-a-change.md#the-json-report) shows
an example. `summary` and `files` are not in it. `measured`, `configuration` and `export_macros` are at the top level, with the
same fields as in `summary`, for the whole project after the change. Pierzu finds `export_macros` with the `#define` lines of the commit in common and of the change.

| Field | Meaning |
|---|---|
| `comparison.reference` | The reference that you gave, for example `main`. |
| `comparison.base` | The full id of the commit in common. |
| `comparison.new` | The number of findings that the change adds. |
| `comparison.worse` | The number of findings that the change makes worse. |
| `comparison.failing` | The number of those findings that give exit code `1`: severity `Warning` or `Error`, and more `unreadable_code` outside test files. |
| `comparison.information` | The number of the other findings, with severity `Info`. They do not fail. |
| `comparison.files_in_git_lfs` | The number of files in Git LFS that Pierzu did not compare. It is `0` when there are none. |
| `skipped` | The files over a [safety limit](known-limits.md#safety-limits) that Pierzu did not compare, one message each, for example `"src/tables.cpp: larger than 10 MB, not compared"`. It is empty when there are none. |
| `findings[].status` | `"new"` or `"worse"`. |
| `findings[].base_value` | The value before the change, or `null` for a new finding or when there is no single value. |
| `needs_human[].kind` | What the change does, for example `pierzu_ignore`. [Checking a change](checking-a-change.md#changes-that-a-person-must-look-at) lists the kinds. |
| `needs_human[].file` | The path relative to the repository root. |
| `needs_human[].line` | The line, starting at 1. It is `0` for the whole file. |
| `needs_human[].message` | The same message as in the text report. |

The other fields of `findings[]` are the same as in the full report.

## Use the JSON report in a script

Example: show the findings with severity `Error`. This example uses `jq`:

```sh
pierzu check . --format json | jq -r '.findings[] | select(.severity == "Error") | "\(.file):\(.line) \(.message)"'
```

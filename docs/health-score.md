# Health score

This page shows how Pierzu calculates the health score of a file and of a project. The score is a number from 1
(very bad) to 100 (no problems).

## The score of a file

Each file starts at 100. Each finding in the file costs points:

| Severity | Cost |
|---|---|
| `Error` | 10 |
| `Warning` | 3 |
| `Info` | 0 |

```text
file score = 100 − 10 × errors − 3 × warnings
```

The score is never less than 1.

These findings cost nothing:

- findings on lines of test code,
- findings that a `// pierzu-ignore` comment suppresses.

## The score of the project

To fail a check when this score is low, use [`--min-health`](continuous-integration.md#fail-the-job-when-the-health-is-low).

The project score is the average of the file scores, weighted by the lines of production code of each file. A
large file has more effect than a small file. Test code has no weight, so a test file does not change the score.

```text
project score = round down ( sum (file score × lines of code) / sum (lines of code) )
```

Pierzu rounds down. Thus one `Warning` in a project makes the score less than 100. A project without lines of code
scores 100.

## Worked example

The `shop` crate from [Getting started](getting-started.md) gives this report:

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

The JSON report gives the lines of code of each file:

```json
  "files": [
    { "file": "src/lib.rs", "lines_of_code": 2, "score": 100 },
    { "file": "src/orders.rs", "lines_of_code": 35, "score": 88 },
    { "file": "src/prices.rs", "lines_of_code": 30, "score": 91 }
  ],
```

(The real output writes each field on its own line.)

**Step 1: the file scores.**

| File | Errors | Warnings | Score |
|---|---|---|---|
| `src/lib.rs` | 0 | 0 | 100 |
| `src/orders.rs` | 0 | 4 | 100 − 4 × 3 = **88** |
| `src/prices.rs` | 0 | 3 | 100 − 3 × 3 = **91** |

**Step 2: the weighted average.**

| File | Score | Lines of code | Score × lines |
|---|---|---|---|
| `src/lib.rs` | 100 | 2 | 200 |
| `src/orders.rs` | 88 | 35 | 3080 |
| `src/prices.rs` | 91 | 30 | 2730 |
| **Total** | | **67** | **6010** |

```text
6010 / 67 = 89.70...
```

**Step 3: round down.** The project score is **89**. This is the `health 89/100` line in the report.

## A file with an error

The C++ file `shapes.cpp` from [Getting started](getting-started.md#check-a-c-project) has 1 `Error`, 4 `Warning`
and 1 `Info` finding:

```text
health    78/100
findings  6 (1 error, 4 warnings, 1 info)
files     1
measured  100% of the code lines
```

```text
100 − 1 × 10 − 4 × 3 − 1 × 0 = 78
```

The project has only this file, so the project score is also 78.

## What the score does not tell you

The score is not normalised by size. Pierzu does not divide the findings by the lines of a file. Each finding costs the
same points in a file of 2,000 lines and in a file of 50 lines.

Example: `src/parser.rs` has 2,000 lines of code and 3 `Warning` findings. `src/units.rs` has 50 lines of code and 3
`Warning` findings:

```text
src/parser.rs  health 91/100
...
src/units.rs  health 91/100
...
```

Both files have the score 91. But `src/parser.rs` has 1 finding in about 670 lines, and `src/units.rs` has 1 finding in
about 17 lines. The score does not show this difference.

Thus, use the score as a trend number, not as a quality grade:

- Compare the score of a project with its score of last week. Do not compare the scores of two different projects.
- Do not read a score of 91 as "91% good". It tells you only how many findings cost points in each file.
- To stop a change that adds problems, use [`--changed-since`](checking-a-change.md). The score is not the gate.

## Improve the score

- Fix the `Error` findings first. Each one costs 10 points.
- Fix findings in large files first. They have more weight in the project score.
- Do not hide findings with `// pierzu-ignore` to improve the score. Use it only when the code is correct.

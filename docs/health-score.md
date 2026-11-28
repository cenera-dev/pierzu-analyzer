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
- findings that a `// pierzu-ignore` comment suppresses,
- findings of `CH-01.lines` and `CH-01.files` (they are about the change, not about a file).

Findings in the baseline cost points. The baseline accepts findings for the ratchet. It does not hide them.

## The score of the project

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
and 2 `Info` findings:

```text
src/shapes.cpp: health 78/100
7 findings (1 error, 4 warnings, 2 info) in 1 file
health 78/100
```

```text
100 − 1 × 10 − 4 × 3 − 2 × 0 = 78
```

The project has only this file, so the project score is also 78.

## The score with `--base`

With `pierzu check --base <ref>`, the report shows only the changed files. The project score is still for the whole
project. Thus the report writes `project health`:

```text
5 findings (0 errors, 5 warnings, 0 info) in 1 file
project health 89/100
```

## Improve the score

- Fix the `Error` findings first. Each one costs 10 points.
- Fix findings in large files first. They have more weight in the project score.
- Do not hide findings with `// pierzu-ignore` to improve the score. Use it only when the code is correct.

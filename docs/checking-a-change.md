# Checking a change

This page shows how to check only what your change makes new or worse. Use it before you merge a branch.

Example: your project has old findings. You do not want to fix them now. You want to know if your branch adds a new problem.

## Check your branch

Go to the folder of the repository. Type this command:

```sh
pierzu check . --changed-since main
```

Pierzu finds the last commit that your branch and `main` have in common. Pierzu analyzes the code of that commit and the code
in your working tree. Then it shows only the findings that are new or worse.

When your change adds no problem, the output is only the summary:

```text
compared with  main (1955a0ec20)
new or worse   0 findings
measured       100% of the code lines
```

The exit code is `0`. The text in parentheses is the start of the id of the commit in common. The `measured` row tells how
much of the code of the whole project Pierzu measured, after your change. See
[Reading the report](reading-the-report.md#4-measured-code-and-settings).

## Find what your change made worse

Example: you add a country to `shipping_cost`. The function gets more `if` statements.

```sh
pierzu check . --changed-since main
```

```text
src/orders.rs
  1  warning  cognitive_complexity   orders::shipping_cost (new)
     cognitive complexity 15 (threshold 15)
     hint: Return early for the special cases, and move nested loops and conditions into their own functions.
  1  warning  cyclomatic_complexity  orders::shipping_cost (new)
     cyclomatic complexity 10 (threshold 10)
     hint: Move a group of branches into its own function, or replace a long if/else chain with a table or a match.

----------------------------------------
compared with  main (1955a0ec20)
new or worse   2 findings
measured       100% of the code lines
```

The exit code is `1`. The findings are under their file, as in the full report. The `hint:` line under a finding tells
one way to fix it. The word in parentheses after the function tells what changed:

| In parentheses | Meaning |
|---|---|
| `new` | The code before your change did not have this finding. |
| `was 12` | The finding was there before, with the value 12. Now the value is higher. |
| `more than before` | The finding was there before. Your change adds more of the same, for example more clones. |

Pierzu does not show old findings that your change did not touch. A function that you only move or rename keeps its old
findings, and they are not new.

To fix the problem, make the function simpler. Then do the check again.

## Find a new function that copies an old one

Example: your branch adds `invoice_total`. The project already has `total`, which does almost the same.

```sh
pierzu check . --changed-since main
```

```text
src/invoices.rs
  1  info  reimplemented_helpers  invoices::invoice_total (new)
     looks like `prices::total` (src/prices.rs:1, 94% similar); reuse it
     hint: Call the existing function, with what differs as a parameter, instead of adding a near copy of it.

----------------------------------------
compared with  main (4e8db6a8d1)
new or worse   0 findings
information    1 finding
measured       100% of the code lines
```

The exit code is `0`, because the finding is an `Info`. Use `total` in your code. Then delete `invoice_total`.
Only a check with `--changed-since` gives this finding. See [Metrics](metrics.md#reimplemented_helpers).

## Changes that a person must look at

Some changes can hide a problem instead of fixing it. Pierzu shows them, and the exit code is `3`.

Example: you put a `pierzu-ignore` comment on `shipping_cost` and you skip a test:

```sh
pierzu check . --changed-since main
```

```text
src/orders.rs
   1  review   pierzu_ignore
      a `pierzu-ignore` comment more: `pierzu-ignore cognitive_complexity: one table of prices`
   2  warning  cyclomatic_complexity  orders::shipping_cost (new)
      cyclomatic complexity 10 (threshold 10)
      hint: Move a group of branches into its own function, or replace a long if/else chain with a table or a match.
  34  warning  skipped_tests          orders (new)
      test `heavy_costs_more` is skipped
      hint: Fix the test or the code under test, then run the test again. Delete a test that has no use.
  34  review   skipped_test
      a test more is skipped: `heavy_costs_more`

----------------------------------------
compared with  main (1955a0ec20)
new or worse   2 findings
review         2 changes that a person has to look at
measured       100% of the code lines
```

A `review` row is not an error. It tells a reviewer where to look. The reviewer decides if the change is correct. A
`review` row for a whole file has `-` in place of the line number.

Pierzu shows these changes. The kind is the word after `review`, and the `kind` field in JSON:

| Kind | What the change does |
|---|---|
| `pierzu_ignore` | It adds a `pierzu-ignore` comment. |
| `lint_suppression` | It switches off a lint or a compiler warning, for example `#[allow(dead_code)]` or `#pragma warning(disable: 4996)`. |
| `skipped_test` | It skips one more test, for example with `#[ignore]` or `DISABLED_`. |
| `removed_test` | It removes a test, or switches a test off with `#[cfg(any())]` or `#if 0`. |
| `fewer_assertions` | It removes assertions from a test. The test keeps its name. |
| `expected_value_changed` | It changes a value in an assertion of a test, for example `42` to `41`, and it also changes production code. The test keeps its name and its number of assertions. |
| `configuration` | It adds or deletes `pierzu.toml`, or changes its settings. |
| `no_longer_analyzed` | A file with findings is still in the project, but Pierzu does not analyze it now. Example: you add it to `.gitignore`, mark it `@generated`, give it an extension that Pierzu does not read, or move it into a folder that `pierzu.toml` ignores. |
| `became_test_code` | Code with findings moves into test code, for example into `tests/` or into a `#[cfg(test)]` module. Most metrics do not measure test code. |

Pierzu counts. A change that moves a `pierzu-ignore` comment or a test to a different file is not shown. A test that
you rename is not shown. A new version of Pierzu can add kinds.

### A test that your change makes weaker

A test fails after your change. Fix the code, not the test. Pierzu shows a test that becomes weaker.

Example: `src/orders.rs` has this test:

```rust
#[test]
fn heavy_costs_more() {
    assert_eq!(shipping_cost(20), 12);
    assert!(shipping_cost(20) > shipping_cost(1));
}
```

You change the price of a heavy parcel from `12` to `14` in `shipping_cost`. The test fails. You change `12` to `14` in
the test:

```sh
pierzu check . --changed-since main
```

```text
src/orders.rs
  11  review  expected_value_changed
      test `heavy_costs_more`: a value in an assertion changed from `12` to `14`, in the same change as production code

----------------------------------------
compared with  main (9771044440)
new or worse   0 findings
review         1 change that a person has to look at
measured       100% of the code lines
```

The exit code is `3`. A reviewer makes sure that the new value is correct.

Pierzu shows a changed value only when your change also changes production code. A change that corrects a test and
changes no production code is not shown. A change to comments or white space only is not a change to production code.
Pierzu compares each assertion with the assertion at the same position in the test. It compares the values only when the
rest of the two assertions is the same.

You keep the old price and remove the second assertion from the test instead:

```text
src/orders.rs
  10  review  fewer_assertions
      test `heavy_costs_more`: 2 assertions before, 1 now

----------------------------------------
compared with  main (9771044440)
new or worse   0 findings
review         1 change that a person has to look at
measured       100% of the code lines
```

Pierzu counts fewer assertions only in a test whose own code changed. Its own code is the test function or the test
macro, with its attributes. Pierzu does not compare white space and comments.

Example: the test calls a helper, and the helper asserts:

```rust
fn heavy_costs_less_than_express() {
    assert!(shipping_cost(20) < express_cost(20));
}

#[test]
fn heavy_costs_more() {
    assert_eq!(shipping_cost(20), 12);
    heavy_costs_less_than_express();
}
```

You remove the assertion from the helper. You do not change the test:

```sh
pierzu check . --changed-since main
```

```text
compared with  main (9771044440)
new or worse   0 findings
measured       100% of the code lines
```

The exit code is `0`. The test has one assertion less, but Pierzu does not show it. A reviewer of the helper sees this
change. You also add a comment to the test, or you change only its white space. The output is the same.

Pierzu counts the assertions in the same way as the metric
[`tests_without_assertions`](metrics.md#tests_without_assertions). An assertion inside another assertion is a part
of it: `assert_eq!(parse(s).unwrap(), 3)` is one assertion. A test with more assertions than before is not shown.
Pierzu does not compare a message that it can find: the message of a standard Rust assertion macro, a text in another
Rust macro, a text after `<<` or `&&` in C++, the last argument of a C++ `..._MESSAGE` macro, and the text of
`FAIL`.

### A change to `pierzu.toml`

Example: you raise a threshold.

```toml
[metrics.cyclomatic_complexity]
warn = 30
```

```text
pierzu.toml
  -  review  configuration
     it is new; it counts from the next comparison, once it is on the reference
```

Pierzu uses the `pierzu.toml` of the commit in common for both sides. Thus your new threshold does not hide a finding of
your own change. The new threshold counts after you merge it.

Pierzu compares the settings of `pierzu.toml`, not its text. Example: the `pierzu.toml` of `main` is:

```toml
[metrics.cyclomatic_complexity]
warn = 12
error = 20
```

You add a comment and change the order of the two lines:

```toml
# Agreed in the review of 2026-11-30.
[metrics.cyclomatic_complexity]
error = 20
warn  = 12
```

```sh
pierzu check . --changed-since main
```

```text
compared with  main (1997bbace2)
new or worse   0 findings
measured       100% of the code lines
```

The exit code is `0`. The settings did not change. These changes do not count:

- comments and spaces;
- the order of the tables and of the lines in a table;
- the form of a number, for example `20` or `20.0`;
- the quotes of a text, for example `'lib/'` or `"lib/"`;
- an empty list, an empty `[cpp]` table or an empty `[metrics]` table, for example `ignore = []`.

Keep `ignore` above the first table. A line below a table is a part of that table. If you move `ignore` below a table,
Pierzu cannot read the file.

These changes need a human:

- a `warn`, `error` or `enabled` that you add, remove or change, also when its value is the default value;
- a `[metrics.<name>]` table that you add or remove, also when it is empty;
- a different order of the items in a list;
- a new or a deleted `pierzu.toml`.

Pierzu also reads the `pierzu.toml` of your change when you edit it. If Pierzu cannot read it, the exit code is `2`.
Example: you add `ignored_macros` above the tables, not in the `[cpp]` table.

```toml
ignore = ["dependencies/"]
ignored_macros = ["MYLIB_API"]
```

```text
pierzu: /home/me/shop/pierzu.toml: TOML parse error at line 2, column 1
  |
2 | ignored_macros = ["MYLIB_API"]
  | ^^^^^^^^^^^^^^
unknown field `ignored_macros`, expected one of `ignore`, `cpp`, `metrics`
```

Move the line into the `[cpp]` table and run the check again.

The `pierzu.toml` of the commit in common can also be one that Pierzu cannot read. If your change does not edit it, the
exit code is `2`, and the message tells you to correct it in the commit in common. If your change corrects it or
deletes it, Pierzu compares both sides with the default settings, and a person must look at the change:

```text
pierzu.toml
  -  review  configuration
     it changed; Pierzu cannot read it in the commit in common, so both sides use the default settings; it counts from the next comparison, once it is on the reference
```

## Exit codes

| Code | Meaning |
|---|---|
| `0` | The change adds no finding that fails, and no change needs a person. |
| `1` | The change adds or makes worse a finding with severity `Warning` or `Error`, or adds code that Pierzu cannot read outside test files. |
| `2` | Pierzu could not do the comparison. Read the message that starts with `pierzu:`. |
| `3` | A change needs a person. Pierzu gives `3` also when there are findings, because a reviewer must look first. |

Findings with severity `Info` are shown, but they do not fail. The summary counts them in the `information` row:

```text
information    1 finding
```

One `Info` finding fails: more `unreadable_code` outside test files. Pierzu cannot measure that code, so it cannot know
if the change hides a problem there. Example output:

```text
src/orders.rs
  12  info  unreadable_code  orders (new)
      code the parser cannot read (first at line 12); Pierzu did not measure all the code around it
      hint: Fix the code if it does not compile. For a C++ export macro, list it in `ignored_macros` in pierzu.toml. Do not change correct code only for the parser.
```

Make the code readable, or, for a C++ export macro, list it in `ignored_macros` in `pierzu.toml`. More code that Pierzu
cannot read in a test file is shown, but it does not fail. A test file is a file in a `tests/`, `test/`, `benches/` or
`examples/` folder, a Rust module named `tests`, or a C++ file named `*_test.cpp` or `test_*.cpp`. A `#[cfg(test)]` module
in `src/` is not a test file for this rule. If that file also has
fewer tests, Pierzu cannot count them, and a person must look:

```text
tests/a_test.cpp
  -  review  removed_test
     the parser reads less of it than before, and it has 1 fewer tests: they cannot be counted
```

### Exit code 2

Examples:

```sh
pierzu check . --changed-since nothing
```

```text
pierzu: cannot compare with "nothing": it names no commit of this repository; write HEAD, a branch, a tag or a full commit id (a short id does not work), with ~2 or ^1 for a parent
```

Pierzu also gives `2` in these cases:

- The folder is not in a git repository.
- The repository has no commit yet. Commit first, then compare.
- The repository is a shallow clone. Get the full history, for example with `git fetch --unshallow`.
- There are unmerged files. Resolve the conflicts first.
- Pierzu cannot read a file of the commit in common.
- Pierzu cannot read the `pierzu.toml` that your change edits. See [A change to `pierzu.toml`](#a-change-to-pierzutoml).

## What Pierzu compares

- The change is everything in your working tree: commits on your branch, staged files, files that are not staged, and new
  files that git does not ignore.
- The reference can be `HEAD`, a branch, a remote branch such as `origin/main`, a tag, or a full commit id. Add `~1` or `^2`
  for a parent.
- Pierzu reads the files of the commit in common from what git stores. It does not change your working tree or your
  repository.
- Line ends do not change the result. A file with CRLF and the same file with LF are equal.
- Pierzu finds the C++ export macros with the `#define` lines of the commit in common and of your change, for both
  sides. Example: your change adds `include/mylib/export.hpp` with `#define MYLIB_API __declspec(dllexport)` and uses
  `MYLIB_API` in a header. Pierzu finds `MYLIB_API` and reads the header. If one side also has a `#define` of the name
  with other text, for example `#define MYLIB_API extern`, Pierzu does not find the macro on either side. See
  [Configuration](configuration.md#c-export-macros-that-pierzu-finds).

### Files in Git LFS

Pierzu does not compare a file in Git LFS. Git stores only a pointer to the file, not its code.

Example: `data/rates.rs` and `data/zones.rs` are in Git LFS. You change `src/orders.rs`:

```sh
pierzu check . --changed-since main
```

```text
compared with  main (09af32037d)
new or worse   0 findings
not compared   2 files in Git LFS
measured       100% of the code lines
```

The exit code is `0`. Pierzu does not analyze the two files, before or after your change. Pierzu does not show a problem
in them. The JSON report gives the number in `comparison.files_in_git_lfs`.

Pierzu finds a file in Git LFS by its pointer: in the commit in common, in the Git index, or in your working tree when
Git did not download the file. Pierzu also does not compare a file in Git LFS that you rename with `git mv` or add with
`git add`. If you move a file with findings into Git LFS, Pierzu shows it as `no_longer_analyzed`, and a person must
look.

### Files over a safety limit

Pierzu does not compare a file that is over a [safety limit](known-limits.md#safety-limits) before or after your change.

Example: `src/tables.cpp` is a generated table of 12 MB. You change `src/orders.rs`:

```sh
pierzu check . --changed-since main
```

```text
compared with  main (09af32037d)
new or worse   0 findings
not compared   src/tables.cpp: larger than 10 MB, not compared
measured       41.1% of the code lines (250000 of 425000 not read)
```

The exit code is `0`. Pierzu does not analyze `src/tables.cpp`, before or after your change. The JSON report gives the
same line in `skipped`.

If your change makes a file go over a limit, a person must look. Pierzu does not see the findings and the tests in the
file any more:

```text
src/rules.rs
  -  review  no_longer_analyzed
     larger than 10 MB now, so it is not analyzed any more

----------------------------------------
compared with  main (09af32037d)
new or worse   0 findings
review         1 change that a person has to look at
not compared   src/rules.rs: larger than 10 MB, not compared
measured       37.9% of the code lines (260000 of 419300 not read)
```

The exit code is `3`.

## Check one folder

Give a folder instead of `.`:

```sh
pierzu check src/orders --changed-since main
```

Pierzu still analyzes the whole project, because a clone can be in two folders. It shows only the findings and the
changes in `src/orders`.

## Fail on low health or unread code too

Add `--min-health` or `--min-coverage`:

```sh
pierzu check . --changed-since main --min-health 80 --min-coverage 100
```

With `--changed-since`, the health and the measured share are those of the whole project after your change. Exit code `3` has priority over
`1`.

## The JSON report

Add `--format json`:

```sh
pierzu check . --changed-since main --format json
```

```json
{
  "version": 14,
  "tool_version": "0.2.0",
  "comparison": {
    "reference": "main",
    "base": "1955a0ec20932c9ec31b0ec65a5261226486e6de",
    "new": 2,
    "worse": 0,
    "failing": 2,
    "information": 0,
    "files_in_git_lfs": 0
  },
  "findings": [
    {
      "metric": "cyclomatic_complexity",
      "metric_version": 2,
      "file": "src/orders.rs",
      "line": 2,
      "unit": "orders::shipping_cost",
      "value": 10.0,
      "threshold": 10.0,
      "severity": "Warning",
      "message": "cyclomatic complexity 10 (threshold 10)",
      "fingerprint": "a895666a8d1eba4477c66598bf970c3de5053e8e",
      "hint": "Move a group of branches into its own function, or replace a long if/else chain with a table or a match.",
      "status": "new",
      "base_value": null
    }
  ],
  "needs_human": [
    {
      "kind": "pierzu_ignore",
      "file": "src/orders.rs",
      "line": 1,
      "message": "a `pierzu-ignore` comment more: `pierzu-ignore cognitive_complexity: one table of prices`"
    }
  ],
  "skipped": []
}
```

This example shows 1 of the 2 findings and 1 of the 2 changes. [Reading the report](reading-the-report.md#the-json-report-of-a-change)
explains the fields.

## Before you use it

- Pierzu runs `git` in the repository. Use `--changed-since` only in repositories that you trust.
- `--changed-since` helps a reviewer. It does not replace the reviewer. [Known limits](known-limits.md#checking-a-change)
  lists the changes that Pierzu does not see.

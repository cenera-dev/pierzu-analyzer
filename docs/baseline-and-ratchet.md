# Baseline and ratchet

This page shows how to accept the findings that you have now, and fail only on new or worse findings.

> **Experimental.** The baseline has known problems (see [Known limits](known-limits.md#baseline)). Do not use it
> to decide if a pull request can be merged. The file format will change.

A **baseline** is a list of accepted findings. The **ratchet** compares the findings of the current code with the
baseline. The code can get better, but it cannot get worse.

The examples use the `shop` crate from [Getting started](getting-started.md). It has 7 findings.

## Write a baseline

Run `pierzu baseline` on the project root:

```sh
pierzu baseline .
```

```text
wrote 7 entries in .pierzu/baseline.json
```

Pierzu writes `.pierzu/baseline.json` in the root of the git repository. The file starts like this:

```json
{
  "version": 1,
  "tool_version": "0.1.0",
  "commit": "486d6f7de7135528c872eb4386a695937daaf15e",
  "metrics": {
    "CX-01": 1,
    "CX-02": 1,
    ...
  },
  "entries": [
    {
      "fingerprint": "442d61dd251d4427f9fc8963fee03f466e01a1df",
      "metric": "CX-01",
      "file": "src/orders.rs",
      "unit": "orders::shipping_cost",
      "value": 11.0
    },
    ...
```

- `commit` is the commit at the time you wrote the baseline (`null` outside a git repository).
- `metrics` gives the version of each metric.
- `entries` has one entry for each accepted finding with severity `Warning` or `Error`. `Info` findings are not
  in the baseline. They never fail.

Commit the file:

```sh
git add .pierzu/baseline.json
git commit -m "Accept the current findings"
```

## Check against the baseline

When `.pierzu/baseline.json` exists, `pierzu check` uses it:

```sh
pierzu check .
```

```text
...
7 findings (0 errors, 7 warnings, 0 info) in 3 files
health 89/100
ratchet (experimental): 0 new, 0 worse, 0 improved, 0 fixed
ratchet passed
```

The 7 findings are still in the report, but they are accepted. The exit code is `0`.

## A change that makes the code worse

A developer makes two changes:

1. Adds one more country to the `if` statement in `shipping_cost`.
2. Adds a function `last_item` that calls `.unwrap()`.

```sh
pierzu check .
```

```text
src/orders.rs:7: Warning CX-01 orders::shipping_cost: cyclomatic complexity 12 (threshold 10)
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
ratchet (experimental): 1 new, 1 worse, 0 improved, 0 fixed
  new: src/orders.rs:40 ER-02 orders::last_item: 1
  worse: src/orders.rs:7 CX-01 orders::shipping_cost: 11 -> 12
ratchet failed
```

The exit code is `1`.

- `new`: the `.unwrap()` in `last_item` is not in the baseline.
- `worse`: the cyclomatic complexity of `shipping_cost` was 11 in the baseline. Now it is 12.

The ratchet does not fail for the old `.unwrap()` in `first_item`, because it is in the baseline.

## The ratchet rules

| Result | When | Fails |
|---|---|---|
| new | A `Warning` or `Error` finding is not in the baseline. | Yes |
| worse | A finding is in the baseline, and its value is higher now. | Yes |
| improved | A finding is in the baseline, and its value is lower now, but it is still a finding. | No |
| fixed | A baseline entry has no finding now. | No |
| (same) | A finding is in the baseline with the same value. | No |

Pierzu finds a finding in the baseline by its **fingerprint**. The fingerprint uses the metric, the file, the unit
name and (for a rule such as `.unwrap()`) the matched code. It does not use the line number. Thus:

- If you add lines above a function, its findings do not become new.
- If you rename a function or move it to a different file, its findings become new. Write the baseline again in
  the same change.

### A file with a parse error

Pierzu does not measure a function that it cannot parse (`PZ-PARSE`). It also does not run the whole-file metrics (for
example `EH-02`) on that file. When the file has a parse error at the time of the first baseline, the baseline has no
entry for these findings. When you repair the syntax error, they are new:

```text
ratchet (experimental): 3 new, 0 worse, 0 improved, 0 fixed
  new: src/orders.rs:7 CX-01 orders::shipping_cost: 11
  new: src/orders.rs:7 CX-02 orders::shipping_cost: 23
  new: src/orders.rs:13 CX-03 orders::shipping_cost: 5
ratchet failed
```

Fix the finding, or accept it with `pierzu baseline .`.

If a file gets a parse error later, Pierzu keeps its entries, with some exceptions
([Known limits](known-limits.md#baseline)). A `pierzu-ignore PZ-PARSE` comment does not change this.

### Exception that never fails

- **A metric with a new version.** When a Pierzu update changes the counting rules of a metric, its version changes.
  Pierzu still compares its findings, but they never fail. The report shows a notice. In this example, the
  baseline has version 0 of `CX-01`, and the current Pierzu has version 1:

  ```text
  ratchet (experimental): 0 new, 0 worse, 0 improved, 0 fixed
    notice: CX-01 changed from version 0 to 1: its findings are compared but never fail; re-baseline with `pierzu baseline .`
  ratchet passed
  ```

  Run `pierzu baseline .` and commit the file. If it stops with `changed version`, see
  [Known limits](known-limits.md#baseline).

## A change that makes the code better

The developer removes the unused function with `#[allow(dead_code)]` from `src/prices.rs`:

```sh
pierzu check .
```

```text
...
health 90/100
ratchet (experimental): 0 new, 0 worse, 0 improved, 1 fixed
  fixed: src/prices.rs EH-02 prices: 1
ratchet passed
```

The `EH-02` finding is fixed. Remove its entry from the baseline:

```sh
pierzu baseline . --prune
```

```text
removed 1 fixed entry in .pierzu/baseline.json
```

`--prune` only removes entries. It never adds an entry and never changes a value. Commit the smaller baseline with
the fix. Then a later change cannot add the same finding again without a failure.

## When to run `pierzu baseline` again

`pierzu baseline .` (without `--prune`) accepts **all** current findings, also new and worse ones. Run it only when
you decide to accept the findings:

- when you start to use Pierzu,
- after a Pierzu update that changes a metric version,
- when you rename or move code on purpose and accept its findings at the new place.

The baseline file is in git. Thus each change to it shows in the pull request, and a reviewer can see it.

To write the baseline for one folder, give the folder:

```sh
pierzu baseline src/legacy
```

Pierzu keeps the entries of the other folders as they are, but it can lose clone entries (`DU-01`, `DU-02`). Prefer
`pierzu baseline .`.

Pierzu does not write a baseline when it cannot read some source files. Thus their accepted findings are not lost.
This does not include files that a mistake in a `.gitignore` file hides.

## What the ratchet compares with

| `.pierzu/baseline.json` exists | The ratchet compares with |
|---|---|
| yes | the baseline |
| no | nothing: there is no ratchet and the exit code is `0` |

## Exit codes

| Code | `pierzu check` | `pierzu baseline` |
|---|---|---|
| `0` | The ratchet passed, or there is no ratchet. | The baseline is written. |
| `1` | The ratchet failed. | (not used) |
| `2` | A tool error: bad arguments, bad `pierzu.toml`, a path without Rust or C++ files. | A tool error, or files that Pierzu cannot read. |

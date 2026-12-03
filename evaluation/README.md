# Evaluation set

This folder measures if the checks of Pierzu are useful. Run it on every release, like a benchmark.

For each check, the evaluation gives:

- **Recall:** the share of planted defects that the check finds.
- **Negative cases that fired:** the number of cases with correct look-alike code where the check reports something.
- **Precision:** the share of findings on real projects that a person labelled `right`. A `doubtful` label counts as
  wrong.

The target for each check is 90% recall and 90% precision.

## Run it

Type this command at the root of the repository:

```sh
cargo run -q -p pierzu-harness -- evaluate evaluation target/tmp/evaluation-report.html corpus/cenera-engine corpus/sella-memory corpus/sueve-history corpus/Sueve-testing
```

The command builds Pierzu in release mode. It writes the report to `target/tmp/evaluation-report.html` and a summary
table to the terminal. The project folders after the report are optional. They are the real projects for the
precision. The exit code is `1` when a case or a project cannot be evaluated.

The command makes one git repository for each case in `target/tmp/evaluation/`. It runs
`pierzu check --changed-since HEAD --format json` in it.

## A case

A case is a folder `cases/<check>/<case>/`:

- `base/` holds the files of the commit before the change.
- `change/` holds the files that the change adds or replaces.
- `expected.json` tells which check must report, and where.

Example: `cases/stubs/rust_todo_in_new_export/expected.json`:

```json
{
  "check": "stubs",
  "description": "A new CSV export function is left as todo!().",
  "expected": [
    {
      "file": "src/report.rs",
      "first_line": 10,
      "last_line": 15
    }
  ]
}
```

- `check` is the name of a metric, or the kind of a change that needs a human (for example `fewer_assertions`).
- `expected` lists the planted defects. A report of the check in `file`, from `first_line` to `last_line`, finds the
  defect. Without the lines, any line of the file finds it. Each report finds one defect.
- An empty `expected` makes a negative case: the check must not report anything.
- `deleted` (optional) lists the files that the change deletes.
- `also_caught_by` (optional) lists other checks that can find the defect instead. Use it only when the documentation
  of the check says so. Example: `reimplemented_helpers` does not report a copy that `renamed_clones` reports.

The name of a negative case starts with `negative_`.

## Rules for a case

- Write realistic code, as a coding agent writes it.
- Make sure that every file compiles: C++ with MSVC (`cl /std:c++latest /EHsc /c`), Rust with
  `rustc --edition 2024 --crate-type lib`. For test files, use a small stand-in header of the test framework.
- Do not change a case to make a check pass. A case that a check misses is a result.

## Labels of real findings

`corpus-labels.json` holds the labels of the findings on the real projects. Each entry names the project, the metric,
the file and the line of a finding, a `label` (`right`, `wrong` or `doubtful`) and `why`. Read the code at the line
before you give a label. A finding without a label is listed in the report as `not labelled`.

`triage.json` holds the share of right findings of the other metrics, from the triage of real findings done by hand.

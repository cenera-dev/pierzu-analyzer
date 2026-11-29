# Configuration

This page shows how to change what Pierzu reports. You write the settings in a file `pierzu.toml`.

## Where to put `pierzu.toml`

Put `pierzu.toml` in the root folder of your git repository. Outside a git repository, put it in the folder that you
analyze. Without a `pierzu.toml`, Pierzu uses the default settings.

Paths in `pierzu.toml` are relative to the folder of the file. Use `/` in paths, also on Windows.

## A complete example

The example project is `shop` (see [Getting started](getting-started.md)), plus a file `src/config.rs` with more
`.unwrap()` calls. Without a configuration, `pierzu check .` gives 14 findings and health 88. Add this `pierzu.toml`:

```toml
ignore = ["src/config.rs"]

[metrics.cyclomatic_complexity]
warn = 12
error = 20

[metrics.exact_clones]
enabled = false

[metrics.panicking_shortcuts]
allow_in = ["src/orders.rs"]
```

Run the check again:

```sh
pierzu check .
```

```text
src/orders.rs:7: Warning cognitive_complexity orders::shipping_cost: cognitive complexity 23 (threshold 15)
src/orders.rs:13: Warning nesting_depth orders::shipping_cost: nesting depth 5 (threshold 4)
src/prices.rs:1: Warning lint_suppressions prices: `dead_code` is switched off
src/orders.rs: health 94/100
src/prices.rs: health 97/100
3 findings (0 errors, 3 warnings, 0 info) in 3 files
health 95/100
```

What changed:

- `cyclomatic_complexity` (value 11) is gone, because the new `warn` threshold is 12.
- `exact_clones` is gone, because the metric is off.
- `panicking_shortcuts` (`.unwrap()`) is gone in `src/orders.rs`, because `allow_in` lists that file.
- Pierzu does not read `src/config.rs`, because `ignore` lists it.

The sections below explain each key.

## Change a threshold: `warn` and `error`

A value metric (for example complexity or length) gives a `Warning` at `warn` and an `Error` at `error`. Both
limits are inclusive: a value equal to the limit counts.

```toml
[metrics.function_length]
warn = 40
error = 80
```

You can set only one of the two. The other one keeps its default:

```toml
[metrics.cyclomatic_complexity]
warn = 12
```

Rules:

- The values must be numbers of 0 or more.
- `warn` must not be more than `error`, also after Pierzu adds the defaults.
- Only value metrics have thresholds. A rule that only finds something (for example `panicking_shortcuts`) has no thresholds.

[Metrics](metrics.md) lists the default thresholds of every metric.

## Switch off a metric: `enabled`

```toml
[metrics.exact_clones]
enabled = false
```

A metric that is off gives no findings. Its entries in the baseline stay as they are. `unreadable_code` and `suppression_problem`
cannot be switched off.

## Accept a metric in some files: `allow_in`

```toml
[metrics.panicking_shortcuts]
allow_in = ["src/main.rs", "build.rs", "tools/"]
```

Pierzu removes the findings of this metric in these paths. The other metrics still report in these paths.

Example: a command-line program can use `.unwrap()` in `src/main.rs`. A library must not.

## Do not read some files: `ignore`

`ignore` is a top-level key. Write it before the first `[metrics...]` section.

```toml
ignore = ["fixtures/", "vendor/", "*.gen.rs"]
```

Pierzu does not read these paths. The patterns use the rules of `.gitignore`:

| Pattern | Matches |
|---|---|
| `fixtures/` | the folder `fixtures` and everything in it, at any depth |
| `/fixtures/` | only the folder `fixtures` in the root |
| `*.gen.rs` | every file whose name ends with `.gen.rs` |
| `src/legacy/old.rs` | this file |

The patterns are case-sensitive on every operating system.

If you analyze a path inside an ignored folder (for example `pierzu check vendor/lib`), Pierzu analyzes it.

Pierzu also does not read files that your `.gitignore` files ignore, hidden files, build folders and generated files.
See [Getting started](getting-started.md#which-files-pierzu-reads).

## Mistakes in `pierzu.toml`

Pierzu stops with exit code `2` when `pierzu.toml` has a mistake. The message starts with the full path of the file.
The examples below show only `.../pierzu.toml`.

A key with a wrong name:

```toml
[metrics.cyclomatic_complexity]
warning = 12
```

```text
pierzu: .../pierzu.toml: TOML parse error at line 2, column 1
  |
2 | warning = 12
  | ^^^^^^^
unknown field `warning`, expected one of `warn`, `error`, `enabled`, `allow_in`
```

A metric that does not exist:

```toml
[metrics.complexity]
warn = 12
```

```text
pierzu: .../pierzu.toml: unknown metric "complexity" in [metrics.complexity]; the metrics you can configure are cognitive_complexity, cyclomatic_complexity, exact_clones, file_length, function_length, lint_suppressions, nesting_depth, panicking_shortcuts, parameter_count, renamed_clones, skipped_tests, stubs, swallowed_errors, unsafe_code
```

A `warn` above the `error`:

```toml
[metrics.cyclomatic_complexity]
error = 8
```

```text
pierzu: .../pierzu.toml: cyclomatic_complexity: the default `warn` (10) is above the `error` (8); set both
```

Thresholds for a rule without thresholds:

```toml
[metrics.panicking_shortcuts]
warn = 1
```

```text
pierzu: .../pierzu.toml: panicking_shortcuts has no thresholds: remove `warn` and `error`
```

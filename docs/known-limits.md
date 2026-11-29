# Known limits

This page tells what Pierzu 0.1 cannot do yet. Example: you check a C++ header, and the report shows this line:

```text
include/api.hpp:3: Info unreadable_code api.hpp: code the parser cannot read (first at line 3); units containing it were not measured
```

Pierzu did not measure part of the file. Thus the health score can be too high.

## Projects that you do not trust

- Run Pierzu only on projects that you trust.
- A name in the project can put a false line or a CI command in the output.
- A file that never ends, or a link to one, can stop Pierzu or use all the memory.
- A link can make Pierzu read a file outside the project. A link at `.pierzu/baseline.json.partial` can make
  `pierzu baseline` write outside it.
- Pierzu has no limit for very large or deeply nested files.
- The `pierzu.toml` of the project can switch off metrics. The report can then show 100/100 and does not tell you.

## C++

The parser cannot read some correct C++ code. It gives `unreadable_code` for code such as:

- a macro before a name: `MYLIB_API int run();`, `class MYLIB_API Sink : public Base {};`
- a pointer to a member function: `void (R::*event)()`, `(reporter->*event)()`
- some deleted operators: `void operator<<(A, B) = delete;`

A file with code that the parser cannot read can have a health of 100. Look for `unreadable_code` before you trust the score.

Nobody has measured Pierzu on a large C++ project yet.

Pierzu counts each `if constexpr` in a chain as a decision, like `if`.

## Which files Pierzu reads

- A mistake in a `.gitignore` file can hide source files. Pierzu does not tell you.
- Pierzu does not tell you when it cannot read a `.gitignore` file.
- A file or folder that Pierzu cannot read gives a warning. The exit code can still be `0`. Look at `skipped` in the
  JSON report.
- If you write a path with different uppercase and lowercase letters, or through a link to a folder, `ignore` and
  `allow_in` can have no effect, and unit names can be wrong. Write the path as it is on the disk.
- If Pierzu cannot read a `Cargo.toml`, the unit names of that crate change.
- Pierzu cannot resolve paths on some RAM disks.

## Suppressions

- A comment inside a C++ `template <...>` list or inside the arguments of an attribute can hide the findings of the
  full function.
- A comment above an `#ifdef` can hide the findings of everything in it.
- A comment can hide the findings of a different function on the same line.
- A comment above an `impl` can hide findings that are in its functions but belong to the file, for example `lint_suppressions`.
- A comment above a statement with attributes, or above a chain of calls, can have no effect on some of its lines.
- A block comment at the start of the next line makes the suppression have no effect.

## Baseline

The baseline is experimental. Do not use it to decide if a pull request can be merged.

- `pierzu baseline` on one folder can lose the clone findings of other folders.
- A file with a parse error can keep or lose the wrong entries.
- A clone can count as fixed when Pierzu cannot read the other copy, or when the other copy is not in the folder.
- A suppressed match above an equal accepted match can make the accepted one new.
- When you switch a metric on again, its findings can pass after a Pierzu update.
- After a Pierzu update, the findings of a changed metric do not fail.
- If `pierzu baseline .` stops with `changed version`, delete `.pierzu/baseline.json` and run it again. This accepts all
  the current findings.
- A pull request can change the baseline file, and thus pass its own check.
- Windows line endings (CRLF) change the fingerprints of clones.
- If a mistake in a `.gitignore` file hides a source file, its entries count as fixed, and `--prune` can remove them.

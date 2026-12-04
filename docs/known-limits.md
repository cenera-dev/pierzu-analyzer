# Known limits

This page tells what Pierzu 0.1 cannot do yet. Example: you check a C++ header, and the report shows this finding:

```text
include/api.hpp
  3  info  unreadable_code  api.hpp
     code the parser cannot read (first at line 3); Pierzu did not measure all the code around it
```

Pierzu did not measure part of the file. Thus the health score can be too high.

## Decisions about pull requests

Do not use Pierzu to decide if a pull request can be merged:

- Without `--min-health`, `--min-coverage` or `--changed-since`, the findings do not change the exit code.
- Code that Pierzu cannot read does not lower the health score. A file with such code can have a health of 100. Use
  `--min-coverage` to fail on it.
- The pull request can change `pierzu.toml` and switch metrics off.

Earlier builds of Pierzu had a baseline. This build does not read `.pierzu/baseline.json`. Delete the file. If your CI used exit code
`1`, it does not fail now. Use `--min-health`.

## Checking a change

`--changed-since` helps a reviewer. These changes are not shown:

- A change that switches off a lint for the whole crate in `Cargo.toml`, or a check in `.clang-tidy`.
- Rust tests that a `macro_rules!` macro writes, and the cases of `rstest` or `test_case`. An `#[rstest]` function is
  one test, whatever its number of cases. An `#[ignore]` or a `#[should_panic]` on one case applies to the whole
  function.
- A test switched off with a `cfg` condition other than `cfg(any())`.
- A `fake_implementations` finding in a C++ file that the change does not touch, when a change to a header makes it
  appear (for example, the change removes `virtual` from the declaration of the member).
- One test switched off and another test switched on in the same change. The number of skipped tests does not change.
- One test deleted and another test added in the same change, or a test renamed and emptied. The number of tests does
  not change.
- A Google Test instantiation disabled with `DISABLED_`, for example `INSTANTIATE_TEST_SUITE_P(DISABLED_Slow, ...)`.
- One disabled suite renamed to another, or one suite switched on and another of the same size switched off. The number
  of skipped tests does not change.
- An assertion replaced by a weaker assertion, for example `assert_eq!(total, 42)` replaced by `assert!(total > 0)`.
  The number of assertions does not change.
- An expected value replaced by a value that is not a literal, for example `42` replaced by `expected`.
- An expected value that changes when the change does not change production code. Pierzu shows it only together with a
  change to production code.
- An expected value that changes in a test that also gets more assertions, or whose assertions move to other
  positions in the test.
- A test that you rename and weaken in the same change, and a test whose name is two times in the same file.
- A test that loses assertions from outside its own code. Examples: a helper that the test calls changes, a C++
  fixture loses its checks, or the test moves to a file where its helper does not assert. Pierzu counts fewer
  assertions only in a test whose own code changes, white space and comments aside. The own code of a test includes
  its attributes, for example `#[should_panic]`.
- A change to the message of an assertion, for example `assert!(ok, "the total")`. For a Rust macro other than the
  standard assertion macros, Pierzu does not compare its texts, because it cannot find its message.
- A changed expected value in a Rust assertion macro whose first arguments have a comma in `<...>` or between `|`,
  for example `assert_eq!(HashMap::<u8, u8>::new().len(), 0)`. Pierzu then compares other arguments.
- A file that moves into an ignored folder and changes in the same change.
- A function that moves into test code and changes in the same change.
- Code without findings that is no longer analyzed. It hides no finding now.

Pierzu does not compare files in Git LFS. Their code is not in Git. The report tells how many files it did not compare.
A file that leaves Git LFS in your change is not compared either. Pierzu does not show its problems. After the merge,
its problems are in the commit in common, and Pierzu does not show them as new. Pierzu finds a new or renamed file in
Git LFS by the pointer in the Git index. `git mv` writes the pointer into the index. Before you add a new file, or a
file that you renamed without `git mv`, with `git add`, the index does not have it: Pierzu compares the file and shows
its problems as new. Only the text and JSON reports give the number of files in Git LFS. The SARIF report does not give
it.

## Projects that you do not trust

- Run Pierzu only on projects that you trust.
- A name in the project can put a false line or a CI command in the output.
- A file that never ends, or a link to one, can stop Pierzu or use all the memory.
- A link can make Pierzu read a file outside the project.
- Pierzu skips a file that is larger than 10 MB, nested more than 1,000 levels deep, or slower than 10 s to parse. See
  [Safety limits](#safety-limits).
- The `pierzu.toml` of the project can switch off metrics. The report can then show 100/100. The
  `pierzu.toml` row of the summary tells you which metrics are off.

## C++

The parser cannot read some correct C++ code. It gives `unreadable_code` for code such as:

- a macro before a name: `MYLIB_API int run();`, `class MYLIB_API Sink : public Base {};`, when Pierzu does not
  [find the macro](configuration.md#c-export-macros-that-pierzu-finds). Pierzu does not find it when its `#define` is
  outside the project or in a build folder, uses another macro, or when another `#define` of the name has other text.
  A `#define` in a submodule or in another repository inside your project folder also counts, and with
  `--changed-since` it counts for both sides. List the macro in [`ignored_macros`](configuration.md#ignore-c-export-macros-ignored_macros).
- a macro with arguments: `MYLIB_EXPORT(1) int run();`. `ignored_macros` does not change it.
- a listed macro that is not directly before a name, a keyword, `~` or `[[`: `void close() MYLIB_API { stop(); }`,
  `if MYLIB_API (ready) {}`, `enum { A MYLIB_API, B };`
- a listed or built-in macro in a pointer to a function, other than `void (CALLBACK *name)(int)` with an optional array
  size: a reference `void (CALLBACK &name)(int)`, a function that returns a pointer to a function
  `void (CALLBACK *find(int))(int)`, or a member `void (CALLBACK *Holder::hook)(int)`
- a listed macro that a backslash divides between two lines
- some functions whose parameter has values in braces as its default: `int f(T* a = {nullptr})`
- a pointer to a member before parentheses, `*` or `&`: `(reporter->*(ready ? a : b))()`, `reporter->**events`
- a conversion function to a pointer to a member: `operator int S::*() const`
- a pointer to a member of `decltype(...)`: `int decltype(value)::*member`
- a pointer to a member of a template with `<`, `<<` or braces in its arguments: `int V<1 << 2, int S::*>::*member`
- a macro before an explicit instantiation with `extern`: `MYLIB_API extern template class S<int>;`. `ignored_macros` does
  not change it. Pierzu can then miss the next function.
- a cast to `decltype(...)` in an expression other than a value or a calculation such as `decltype(n)(n) + 1`. Examples:
  `decltype(s)(s).size()`, `decltype(n)()`, `decltype(n){n}`, `decltype(n)(n) ? a : b`
- a macro call without `;` in a class body, or between `#if` and `#endif`: `DECLARE_PROPERTY(int, x)`
- an enumerator directly after a preprocessor line other than `#undef` in an enum: `#define Y 2` or
  `#pragma warning(disable : 4100)` and then `B` on the next line. Also an enumerator after `#undef` when an `#else`,
  `#elif` or `#endif` line comes before the `#undef` in the enum.
- a `#define` without a value, or an empty `#pragma`, with a space at its end. Delete the space.
- a preprocessor line with `/*` in a string or in a `//` comment: `#define FILES "src/*.h"`
- a preprocessor line that ends with an odd `/`: `#define PORT 1 ///`, `#define SITE 1 // http://a/b/`. Add a space or delete
  the `/`.

The parser joins the last three with the code below. Pierzu gives `unreadable_code` and measures the rest of the file as usual.
If the first line of a function is joined and its `{` is on the next line, Pierzu reports the findings of its body on the file.
A `pierzu-ignore` comment directly below or above such a line can have no effect, or Pierzu can say that it suppresses nothing.
Pierzu does not find a joined line in a file whose lines end with only a carriage return, or after a raw string without an end in an
inactive `#define`.

Pierzu can also read some code incorrectly and not give `unreadable_code`. When Pierzu does not find `MYLIB_API` and it
is not in `ignored_macros`, Pierzu reads a class such as `class MYLIB_API Settings { ... };` as a function. Example: a class of 82 lines gives this finding:

```text
a.hpp
  1  warning  function_length  Settings
     function length 82 (threshold 50)
```

With `MYLIB_API` in `ignored_macros`, this finding is gone.

With `ignored_macros`, Pierzu does not change the macro in `template class MYLIB_API Sink<int>;`, because the parser can
also read it with the macro. Pierzu does not change a macro after `return`, `requires`, `&&`, `||` and similar code,
where the name can be a value.

Pierzu reads the [calling conventions that it knows](configuration.md#c-calling-conventions-that-pierzu-knows) as blank
space also when your project uses the name for something else. Example: your project has a type `CALLBACK`. Pierzu
reads `CALLBACK done = finish;` in a function as `done = finish;` and does not give `unreadable_code`. Rename the type.

If two macros stand next to each other and you list only one, Pierzu can miss findings and not give `unreadable_code`.
Example: with only `MYLIB_API` in the list, Pierzu does not report `abort()` in
`void f() { MYLIB_LOG MYLIB_API abort(); }`, and does not report the empty `catch` after `MYLIB_LOG MYLIB_API try {` or
`MYLIB_API MYLIB_LOG try {`. List both macros.

Code that the parser cannot read can divide the code below a `pierzu-ignore` comment. The comment then applies only to the
first part. Example: `MAC(a)` has no `;`, so Pierzu reports `abort()`:

```cpp
// pierzu-ignore panicking_shortcuts: checked above
MAC(a)
if (x) {
    abort();
}
```

Write the comment again directly above the `if`. The parser can also read the end of a block incorrectly, for example
after `if (x) { foo(1) MAC }`. A comment above that `if` can then also apply to the next statement.

A `}` that has no `{` can end test code too early. Pierzu can then report findings in the test code that follows.

Pierzu does not look for what comes after the macro past an `#else`, `#elif` or `#endif` line. It also does not change the
macro after `extern template`.

`/*` or `//` in the header name of a module import (`import <a/*b.h>;`) starts a comment for `ignored_macros`. Pierzu
does not change the listed names that come after it, until the comment ends.

A `/* ... */` comment on one line in a `#define` of more than one line can make the parser end the macro at the comment
when more text of the macro comes after it, for example `/* NOLINTNEXTLINE(...) */ \`. Pierzu then reads the comment as
blank space, and the parser reads the macro. Thus `lint_suppressions` does not count a `NOLINT` in such a comment. A
`/* ... */` comment that continues on the next line in such a `#define`, or that has more text after it in a `#define` of
one line (`#define SUM 1 /* first */ + 2`), still makes the parser end the macro at the comment. Pierzu then reads the
rest of the macro as code and can give `unreadable_code`. Put the comment after the macro.

Pierzu reads a call by a plain name with a type or a declaration in its arguments as a macro call, for example
`NEW_ARRAY(Font, uint8_t, n)`. Thus Pierzu does not give `unreadable_code` for such a call in code that does not compile,
for example `compute(x, int)`. The compiler reports it.

A file with code that the parser cannot read can have a health of 100. Look at the `measured` row of the summary
and for `unreadable_code` before you trust the score.

Nobody has measured Pierzu on a large C++ project yet.

Pierzu counts each `if constexpr` in a chain as a decision, like `if`.

## Which files Pierzu reads

- A mistake in a `.gitignore` file can hide source files. Pierzu does not tell you.
- Pierzu does not tell you when it cannot read a `.gitignore` file.
- A file or folder that Pierzu cannot read gives a warning. The exit code can still be `0`. Look at `skipped` in the
  JSON report.
- A file over a [safety limit](#safety-limits) gives a warning, and Pierzu does not analyze it.
- If you write a path with different uppercase and lowercase letters, or through a link to a folder, `ignore` and
  `allow_in` can have no effect, and unit names can be wrong. Write the path as it is on the disk.
- If Pierzu cannot read a `Cargo.toml`, the unit names of that crate change.
- Pierzu cannot resolve paths on some RAM disks.

## Safety limits

Pierzu does not analyze a file that is over one of these limits. One unusual file cannot stop or crash the run:

| Limit | Message |
|---|---|
| The file is larger than 10 MB. | `src/tables.cpp: larger than 10 MB, not analyzed` |
| The syntax tree of the file is more than 1,000 levels deep. | `src/parser.rs: nested more than 1,000 levels deep, not analyzed` |
| The parser needs more than 10 seconds for the file. | `src/huge.cpp: takes more than 10 s to parse, not analyzed` |

Example: you check a project with a generated table of 12 MB:

```sh
pierzu check .
```

```text
pierzu: warning: src/tables.cpp: larger than 10 MB, not analyzed
health    100/100
findings  0 (0 errors, 0 warnings, 0 info)
files     4
measured  41.1% of the code lines (250000 of 425000 not read)
```

Pierzu analyzes the other files. The JSON report gives the same message in `skipped`. The lines of the file are not
measured, so `--min-coverage` sees them.

The nesting limit counts the levels of the syntax tree, not only blocks. Each nested block, each `else if` and each
operator in a long expression adds levels. For example, more than 500 nested `if` blocks or an `a + b + c ...` with 1,000 terms are
over the limit. Normal code is far below it.

You cannot change the limits.

The time limit depends on the speed of the computer. A file that the parser needs about 10 seconds for can be analyzed
in one run and not in the next run. Normal files need much less than one second.

With `--changed-since`, Pierzu does not compare a file that is over a limit before or after the change. See
[Checking a change](checking-a-change.md#files-over-a-safety-limit). Only the text and JSON reports name these files.
The SARIF report does not.

## Suppressions

- A comment inside a C++ `template <...>` list or inside the arguments of an attribute can hide the findings of the
  full function.
- A comment above an `#ifdef` can hide the findings of everything in it.
- A comment can hide the findings of a different function on the same line.
- A comment above an `impl` can hide findings that are in its functions but belong to the file, for example `lint_suppressions`.
- A comment above a statement with attributes, or above a chain of calls, can have no effect on some of its lines.
- A block comment at the start of the next line makes the suppression have no effect.

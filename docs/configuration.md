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
src/orders.rs  health 94/100
   7  warning  cognitive_complexity  orders::shipping_cost
      cognitive complexity 23 (threshold 15)
  13  warning  nesting_depth         orders::shipping_cost
      nesting depth 5 (threshold 4)

src/prices.rs  health 97/100
   1  warning  lint_suppressions     prices
      `dead_code` is switched off

----------------------------------------
health       95/100
findings     3 (0 errors, 3 warnings, 0 info)
files        3
measured     100% of the code lines
pierzu.toml  exact_clones switched off; panicking_shortcuts allowed in some files; 1 file or folder ignored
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

A metric that is off gives no findings. `unreadable_code` and `suppression_problem`
cannot be switched off.

## Accept a metric in some files: `allow_in`

```toml
[metrics.panicking_shortcuts]
allow_in = ["src/main.rs", "build.rs", "tools/"]
```

Pierzu removes the findings of this metric in these paths. The other metrics still report in these paths.

Example: a command-line program can use `.unwrap()` in `src/main.rs`. A library must not.

## Add your own assertions: `assertion_macros`

`tests_without_assertions` reports a test that has no assertion. Pierzu knows the assertions of the usual test
frameworks (see [Metrics](metrics.md#tests_without_assertions)). If your project has its own assertion macros, add
their names. Example: this is `tests/shapes_test.cpp`. `VERIFY_AREA` comes from a header of the project.

```cpp
#include <gtest/gtest.h>

#include "shapes.hpp"
#include "verify.hpp"

TEST(Shapes, Area) {
    Rect rect{2, 3};
    VERIFY_AREA(rect, 6);
}
```

Run the check without a configuration:

```text
tests/shapes_test.cpp
  6  info  tests_without_assertions  shapes_test.cpp
     test `TEST(Shapes, Area)` has no assertion; it passes whatever the code does
```

Add the start of the names to `pierzu.toml`:

```toml
[metrics.tests_without_assertions]
assertion_macros = ["VERIFY_"]
```

Run the check again. The finding is gone, because `VERIFY_AREA` starts with `VERIFY_`.

Rules:

- Each name is the start of a name: `VERIFY_` adds `VERIFY_AREA`, `VERIFY_EQ` and all other names that start with
  `VERIFY_`. Uppercase and lowercase letters are different.
- The names apply to macros and to calls of functions and methods, in Rust and in C++. In Rust, write the name without
  `!`: `ensure` adds `ensure!` and `ensure_eq!`.
- Use only the letters `A` to `Z` and `a` to `z`, digits and `_`. Do not start with a digit.
- Only `tests_without_assertions` takes this key.

## Do not read some files: `ignore`

`ignore` is a top-level key. Write it before the first section (`[cpp]` or `[metrics...]`).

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

## Ignore C++ export macros: `ignored_macros`

Many C++ libraries write a macro before the names that they export. The parser does not know what the macro means.
Pierzu finds most of these macros by itself: see
[C++ export macros that Pierzu finds](#c-export-macros-that-pierzu-finds). Use `ignored_macros` for a macro that Pierzu
does not find. Example: this is `include/api.hpp`, and the project does not define `MYLIB_API`.

```cpp
#pragma once

class MYLIB_API Sink : public Base {
public:
    MYLIB_API void close() {
        abort();
    }
};
```

Run the check without a configuration:

```sh
pierzu check .
```

```text
include/api.hpp
  3  info  unreadable_code  api.hpp
     code the parser cannot read (first at line 3); Pierzu did not measure all the code around it

----------------------------------------
health    100/100
findings  1 (0 errors, 0 warnings, 1 info)
files     1
measured  14.2% of the code lines (6 of 7 not read)
```

Pierzu did not measure the class. List the macro in `pierzu.toml`:

```toml
[cpp]
ignored_macros = ["MYLIB_API"]
```

Run the check again:

```text
include/api.hpp  health 97/100
  6  warning  panicking_shortcuts  Sink::close
     the call ends the program

----------------------------------------
health    97/100
findings  1 (0 errors, 1 warning, 0 info)
files     1
measured  100% of the code lines
```

Pierzu now reads each `MYLIB_API` as blank space of the same length. The line numbers do not change.

Rules:

- Write the full name of the macro. Uppercase and lowercase letters are different.
- Use only the letters `A` to `Z` and `a` to `z`, digits and `_`. Do not start with a digit. Do not list a C++ keyword.
- Pierzu ignores the macro only directly before a name, a keyword, `~` or `[[`: `class MYLIB_API Sink`,
  `MYLIB_API void close();`. Pierzu also ignores it after the type and the `(` of a pointer to a function, before
  the `*`: `void (MYLIB_API *callback)(int)`.
- Pierzu does not change the macro in other places: `DECLARE(MYLIB_API, Foo)`, `int x = MYLIB_API;`, `[[MYLIB_API]]`,
  `void close() MYLIB_API;`.
- List only macros that expand to nothing or to an attribute. Do not list a type, a value or the name of a variable. If
  you do, Pierzu can read correct code as `unreadable_code` and not measure it.
- Pierzu does not change a macro with arguments: `MYLIB_API(x)`.
- Pierzu does not change comments, strings, character literals and preprocessor lines.
- The setting has no effect on Rust files.
- Pierzu does not tell you when a name in the list is not used.
- Write a space between a string and the macro. Pierzu cannot read `extern "C"MYLIB_API void f();`.

The macro is blank space for all metrics:

- A line that contains only the macro is not a line of code.
- A suppression above a line that contains only the macro does not apply to the code below that line.
- If only the macro is before a comment on a line, the comment can be a suppression.

If the parser cannot read a part of a file without the macro, but could read that part with it, Pierzu keeps the macro
there. If the result is still worse, Pierzu keeps the macros in the complete file. Look for `unreadable_code` in that file.

A new name in the list can give new findings, because Pierzu now reads code that it did not read before. In the example
above, the finding on line 6 was not in the first report.

### C++ calling conventions that Pierzu knows

Example: a Windows program starts a thread. This is `src/worker.cpp`:

```cpp
#include <windows.h>
#include <cstdlib>

typedef void (CALLBACK *done_callback)(int);

DWORD WINAPI run_worker(LPVOID parameter) {
    if (parameter == nullptr) {
        abort();
    }
    return 0;
}
```

Run the check without a configuration:

```sh
pierzu check .
```

```text
src/worker.cpp  health 97/100
  8  warning  panicking_shortcuts  run_worker
     the call ends the program

----------------------------------------
health    97/100
findings  1 (0 errors, 1 warning, 0 info)
files     1
measured  100% of the code lines
```

Pierzu reads `CALLBACK` and `WINAPI` as blank space. You do not list them in `ignored_macros`. Pierzu knows these
names in every project:

- Windows: `WINAPI`, `APIENTRY`, `CALLBACK`, `NTAPI`, `PASCAL`, `APIPRIVATE`, `STDMETHODCALLTYPE`
- Vulkan: `VKAPI_ATTR`, `VKAPI_CALL`, `VKAPI_PTR`
- Microsoft C++: `__stdcall`, `__cdecl`, `__fastcall`, `__vectorcall`

Rules:

- Pierzu uses the same rules as for the names in `ignored_macros`.
- Pierzu also ignores these names after the type and the `(` of a pointer to a function, before the `*`:
  `typedef void (CALLBACK *done_callback)(int);`. This is also true for the names in `ignored_macros`.
- A `#define` of the name in your project does not change this. Example: with `#define CALLBACK __stdcall` in the
  project, Pierzu still reads `CALLBACK` as blank space.
- The names are not in the `export macros` row of the report, and not in the JSON report.
- You can also list a name in `ignored_macros`. This changes nothing.

### C++ export macros that Pierzu finds

Example: a library defines its export macro in `include/mylib/export.hpp`.

```cpp
#pragma once

#if defined(_WIN32)
#  if defined(MYLIB_BUILDING)
#    define MYLIB_API __declspec(dllexport)
#  else
#    define MYLIB_API __declspec(dllimport)
#  endif
#else
#  define MYLIB_API __attribute__((visibility("default")))
#endif
```

`include/api.hpp` uses the macro:

```cpp
#pragma once
#include "mylib/export.hpp"
#include <cstdlib>

class MYLIB_API Sink {
public:
    void close() {
        abort();
    }
};
```

Run the check without a configuration:

```sh
pierzu check .
```

```text
include/api.hpp  health 97/100
  8  warning  panicking_shortcuts  Sink::close
     the call ends the program

----------------------------------------
health         98/100
findings       1 (0 errors, 1 warning, 0 info)
files          2
measured       100% of the code lines
export macros  MYLIB_API
```

Pierzu found `MYLIB_API` and read it as if it was in `ignored_macros`. The `export macros` row names the macros
that Pierzu found. The row is not in the report when Pierzu finds none. The JSON report names them in
`summary.export_macros`.

Pierzu finds a macro when all these conditions are true:

- Each `#define` of the name in the project has no arguments.
- Each `#define` of the name is empty, or contains only `__declspec(...)`, `__attribute__((...))`, standard attributes
  `[[...]]` and the calling conventions `__cdecl`, `__stdcall`, `__fastcall` and `__vectorcall`. A comment after them
  is permitted. Examples: `#define MYLIB_NO_UNIQUE_ADDRESS [[msvc::no_unique_address]]`, `#define MYLIB_CALL __cdecl`.
- The C++ code that you analyze uses the name. Generated files do not count.
- The name is not `final`, `override`, `import` or `module`.

Pierzu reads the `#define` lines of all the C++ files of the project, also outside the folder that you analyze. It does
not read the files that `ignore` or `.gitignore` leave out. Example: with `pierzu check src`, Pierzu also reads the
definition in `include/mylib/export.hpp`.

Pierzu does not find a macro in these examples:

- Another `#define` of the name contains other text: `#define MYLIB_API extern`. Add the name to `ignored_macros` if
  you want Pierzu to ignore it.
- The `#define` uses another macro: `#define MYLIB_DEPRECATED_API MYLIB_API __declspec(deprecated)`.
- The `#define` has arguments: `#define MYLIB_API(type) type`.
- The `#define` is in a file outside the project, or in a build folder that `.gitignore` leaves out.
- Pierzu cannot read a file or a folder of the project. Then Pierzu finds no macro.

A name in `ignored_macros` is always ignored, whatever its `#define`. It is not in the `export macros` row.

Pierzu uses the same rules as for `ignored_macros`. If the parser can read less of a file without a macro, Pierzu keeps
the macro there.

With `--changed-since`, Pierzu uses the `#define` lines of the commit in common and of your change, for both sides. See
[Checking a change](checking-a-change.md#what-pierzu-compares).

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
unknown field `warning`, expected one of `warn`, `error`, `enabled`, `allow_in`, `assertion_macros`
```

A metric that does not exist:

```toml
[metrics.complexity]
warn = 12
```

```text
pierzu: .../pierzu.toml: unknown metric "complexity" in [metrics.complexity]; the metrics you can configure are cognitive_complexity, cyclomatic_complexity, exact_clones, fake_implementations, file_length, function_length, lint_suppressions, nesting_depth, panicking_shortcuts, parameter_count, reimplemented_helpers, renamed_clones, skipped_tests, stubs, swallowed_errors, tests_without_assertions, unsafe_code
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

`assertion_macros` for a metric that reads no assertions:

```toml
[metrics.panicking_shortcuts]
assertion_macros = ["VERIFY_"]
```

```text
pierzu: .../pierzu.toml: panicking_shortcuts reads no assertions: remove `assertion_macros`
```

A name in `ignored_macros` that cannot be a macro:

```toml
[cpp]
ignored_macros = ["MYLIB-API"]
```

```text
pierzu: .../pierzu.toml: `ignored_macros` in [cpp]: "MYLIB-API" is not a macro name: use only the letters A-Z and a-z, digits and `_`, and do not start with a digit
```

A C++ keyword in `ignored_macros`:

```toml
[cpp]
ignored_macros = ["class"]
```

```text
pierzu: .../pierzu.toml: `ignored_macros` in [cpp]: "class" is a C++ keyword, not a macro name
```

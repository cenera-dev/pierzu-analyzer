// lint_suppressions positive: `#pragma GCC diagnostic ignored "..."` is a Warning.
// Expected: Warning on line 3.
#pragma GCC diagnostic ignored "-Wunused-variable"

int f() {
    return 0;
}

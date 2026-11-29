// lint_suppressions positive: MSVC `#pragma warning(disable: ...)`, one finding per warning number.
// Expected: Warning on line 3, two Warnings on line 4.
#pragma warning(disable: 4996)
#pragma warning(disable: 4244 4267)

int f() {
    return 0;
}

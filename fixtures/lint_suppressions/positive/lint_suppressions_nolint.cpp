// lint_suppressions positive: a no-lint comment with no check list is one Warning; with a list,
// one Warning per check. Expected: Warning on line 3, two Warnings on line 4.
long a = 0;  // NOLINT
long b = 0;  // NOLINT(google-runtime-int, cert-err58-cpp)

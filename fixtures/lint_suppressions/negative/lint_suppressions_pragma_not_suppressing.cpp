// lint_suppressions negative: pragmas that do not suppress a warning. Expected: no finding.
#pragma once
#pragma GCC diagnostic push
#pragma GCC diagnostic warning "-Wshadow"
#pragma clang diagnostic error "-Wconversion"
#pragma GCC diagnostic pop
#pragma warning(push)
#pragma warning(default: 4996)
#pragma warning(pop)

int f() {
    return 0;
}

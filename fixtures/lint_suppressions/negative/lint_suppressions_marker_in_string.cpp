// lint_suppressions negative: suppression markers inside string literals are not comments.
// Expected: no finding.
const char* a = "// NOLINT";
const char* b = "#pragma GCC diagnostic ignored \"-Wall\"";

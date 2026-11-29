// parameter_count edge: parameters with defaults (`optional_parameter_declaration`) count.
// 3 plain + 2 defaulted = 5. Expected: Warning, value 5.
int with_defaults(int a, int b, int c, int d = 1, int e = 2) {
    return a + b + c + d + e;
}

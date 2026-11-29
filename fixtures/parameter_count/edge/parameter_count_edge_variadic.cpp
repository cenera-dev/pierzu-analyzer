// parameter_count edge: a C variadic `...` counts as 1. 4 + 1 = 5.
// Expected: Warning, value 5.
int log_values(int a, int b, int c, int d, ...) {
    return a + b + c + d;
}

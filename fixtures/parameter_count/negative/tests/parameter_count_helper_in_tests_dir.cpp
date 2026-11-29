// parameter_count negative: a six-parameter helper in a file under tests/ is test code.
// Expected: no finding.
int helper(int a, int b, int c, int d, int e, int f) {
    return a + b + c + d + e + f;
}

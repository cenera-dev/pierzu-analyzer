// parameter_count edge: lambdas are not units, so a six-parameter lambda is not measured;
// `outer` itself has no parameters. Expected: no finding.
int outer() {
    auto f = [](int a, int b, int c, int d, int e, int g) { return a + b + c + d + e + g; };
    return f(1, 2, 3, 4, 5, 6);
}

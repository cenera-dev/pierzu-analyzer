// parameter_count edge: the implicit `this` does not count; four parameters.
// Expected: no finding.
struct Counter {
    int add(int a, int b, int c, int d) {
        return a + b + c + d;
    }
};

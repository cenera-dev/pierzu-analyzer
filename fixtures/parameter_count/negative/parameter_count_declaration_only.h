// parameter_count negative: declarations without a body and `= delete` are not units.
// Expected: no finding.
int many(int a, int b, int c, int d, int e, int f, int g);

struct Wide {
    Wide(int a, int b, int c, int d, int e) = delete;
};

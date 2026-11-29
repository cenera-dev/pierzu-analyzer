// unsafe_code positive: `static_cast` to a numeric primitive is Info (possible truncation).
// Expected: Info on lines 4, 5, 6 and 7, unit narrow.
int narrow(double d, int n) {
    int a = static_cast<int>(d);
    float b = static_cast<float>(n);
    double c = static_cast<double>(a);
    return a + static_cast<int>(b + c);
}

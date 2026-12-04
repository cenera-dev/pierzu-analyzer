// unsafe_code positive: `static_cast` to an integer type is Info (possible truncation). A cast to a floating-point
// type is not reported. Expected: Info on lines 4 and 7, unit narrow.
int narrow(double d, int n) {
    int a = static_cast<int>(d);
    float b = static_cast<float>(n);
    double c = static_cast<double>(a);
    return a + static_cast<int>(b + c);
}

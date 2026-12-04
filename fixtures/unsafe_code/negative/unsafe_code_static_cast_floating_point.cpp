// unsafe_code negative: `static_cast` to `float`, `double` or `long double` is not reported. Expected: no finding.
double average(long long total, int count) {
    float rough = static_cast<float>(total);
    long double exact = static_cast<long double>(total);
    long double same = static_cast<double long>(count);
    return static_cast<double>(rough) + static_cast<double>(exact) / static_cast<double>(same);
}

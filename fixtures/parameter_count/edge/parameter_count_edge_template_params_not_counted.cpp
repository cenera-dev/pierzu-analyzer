// parameter_count edge: template parameters do not count; four function parameters.
// Expected: no finding.
template <typename A, typename B, typename C, int N>
int mix(A a, B b, C c, int d) {
    return N + d;
}

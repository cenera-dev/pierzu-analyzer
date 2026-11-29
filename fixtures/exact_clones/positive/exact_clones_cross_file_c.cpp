// exact_clones positive (C++): same body as `exact_clones_cross_file_a.cpp`, out-of-class definition,
// different comments and layout (comments and whitespace are not tokens).
// Expected: group of 3 across files -> one Warning here (value 3), at line 10, unit `dsp::Filter::rolling_mean`.
#include <vector>

namespace dsp {
class Filter {
    std::vector<double> rolling_mean(const std::vector<double>& data, std::size_t window);
};
std::vector<double> Filter::rolling_mean(const std::vector<double>& data, std::size_t window) {
    std::vector<double> result;  // output buffer
    if (window == 0 || data.size() < window) { return result; }
    /* prime the first window */
    double sum = 0.0;
    for (std::size_t i = 0; i < window; ++i) { sum += data[i]; }
    result.push_back(sum / window);
    for (std::size_t i = window; i < data.size(); ++i) {
        sum += data[i]
            - data[i - window];
        result.push_back(sum / window);
    }
    return result;
}
}  // namespace dsp

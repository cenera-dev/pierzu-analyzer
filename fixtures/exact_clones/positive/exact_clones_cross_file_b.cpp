// exact_clones positive (C++): same body as `exact_clones_cross_file_a.cpp`, as a method defined in a class body.
// Expected: group of 3 across files -> one Warning here (value 3), at line 8, unit `Series::smooth`.
#include <vector>

class Series {
public:
    static std::vector<double> smooth(const std::vector<double>& data,
                                      std::size_t window) {
        std::vector<double> result;
        if (window == 0 || data.size() < window) {
            return result;
        }
        double sum = 0.0;
        for (std::size_t i = 0; i < window; ++i) {
            sum += data[i];
        }
        result.push_back(sum / window);
        for (std::size_t i = window; i < data.size(); ++i) {
            sum += data[i] - data[i - window];
            result.push_back(sum / window);
        }
        return result;
    }
};

// exact_clones positive (C++, maximality): identical function bodies whose inner `for` blocks are
// also eligible clones. Only the outer bodies are reported.
// Expected: group of 2 -> Warnings at lines 7 and 24 (value 2); nothing for lines 9 and 26.
#include <cmath>
#include <vector>

int normalize_rows(std::vector<std::vector<double>>& grid, double floor) {
    int changed = 0;
    for (auto& row : grid) {
        double total = 0.0;
        for (double cell : row) {
            total += std::fabs(cell);
        }
        if (total > floor && std::isfinite(total)) {
            for (auto& cell : row) {
                cell = std::fmin(std::fmax(cell / total, floor), 1.0);
            }
            changed += 1;
        }
    }
    return changed;
}

int normalize_columns(std::vector<std::vector<double>>& grid, double floor) {
    int changed = 0;
    for (auto& row : grid) {
        double total = 0.0;
        for (double cell : row) {
            total += std::fabs(cell);
        }
        if (total > floor && std::isfinite(total)) {
            for (auto& cell : row) {
                cell = std::fmin(std::fmax(cell / total, floor), 1.0);
            }
            changed += 1;
        }
    }
    return changed;
}

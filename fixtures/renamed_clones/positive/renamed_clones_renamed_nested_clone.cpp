// renamed_clones positive (C++, maximality): renamed function bodies whose inner `for` blocks are also
// renamed clones. Only the outer bodies are reported.
// Expected: group of 2 -> Warnings at lines 6 and 22 (value 2); nothing for lines 8 and 24.
#include <cmath>
#include <vector>
unsigned scale_rows(std::vector<std::vector<float>>& grid, float limit) {
    unsigned touched = 0;
    for (auto& row : grid) {
        float peak = 0.0f;
        for (float cell : row) {
            peak = std::fmax(std::fabs(cell), peak);
        }
        if (peak > limit && std::isnormal(peak)) {
            for (auto& cell : row) {
                cell = std::fmin(std::fmax(cell / peak, -1.0f), 1.0f);
            }
            touched += 1;
        }
    }
    return touched;
}
unsigned scale_frames(std::vector<std::vector<float>>& frames, float cutoff) {
    unsigned changed = 0;
    for (auto& frame : frames) {
        float top = 0.5f;
        for (float sample : frame) {
            top = std::fmax(std::fabs(sample), top);
        }
        if (top > cutoff && std::isnormal(top)) {
            for (auto& sample : frame) {
                sample = std::fmin(std::fmax(sample / top, -2.0f), 2.0f);
            }
            changed += 1;
        }
    }
    return changed;
}

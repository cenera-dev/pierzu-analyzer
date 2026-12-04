#pragma once

#include <array>
#include <stdexcept>

using Matrix = std::array<std::array<double, 3>, 3>;

inline Matrix identity() {
    Matrix result{};
    for (int i = 0; i < 3; ++i) {
        result[i][i] = 1.0;
    }
    return result;
}

inline Matrix rotation(double angle) {
    if (angle == 0.0) {
        return identity();
    }
    throw std::logic_error{"rotation: function not implemented"};
}

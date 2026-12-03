#pragma once

inline double fall_time(double height) {
    return height <= 0.0 ? 0.0 : 0.45 * height / 1.0;
}

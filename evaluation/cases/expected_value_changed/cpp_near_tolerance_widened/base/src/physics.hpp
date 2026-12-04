#pragma once

inline double fall_time(double height) {
    return height <= 0.0 ? 0.0 : 0.4515 * height / 1.0;
}

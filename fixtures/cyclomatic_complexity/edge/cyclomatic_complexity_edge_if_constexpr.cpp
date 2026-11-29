// cyclomatic_complexity edge (C++): `if constexpr` counts like `if`; template parameters are dropped from the name.
// size_class = 10 -> Warning. Finding line = the line of the name, not the `template` line.
template <typename T>
int size_class(T value) {
    if constexpr (sizeof(T) == 1) { // +1 if
        return 1;
    } else if constexpr (sizeof(T) == 2) { // +1 if
        return 2;
    } else if constexpr (sizeof(T) == 4) { // +1 if
        return 4;
    } else if constexpr (sizeof(T) == 8) { // +1 if
        return 8;
    }
    if (value > 0 && value < 10 || value == 100) { // +1 if, +1 &&, +1 ||
        return 0;
    }
    for (int i = 0; i < 2; ++i) {} // +1 for
    return value > 0 ? 16 : -1; // +1 ?:
}

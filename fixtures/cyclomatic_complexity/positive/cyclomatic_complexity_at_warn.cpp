// cyclomatic_complexity expected: classify = 10 -> Warning (boundary: exactly at warn 10).
// Counted: 1 base + the increments marked on each line.
const char* classify(int n, bool flag) {
    if (n < 0 && flag) { // +1 if, +1 &&
        return "neg";
    } else if (n == 0 || !flag) { // +1 if (else if is its own if_statement), +1 ||
        return "zero";
    } else if (n < 10) { // +1 if
        return "small";
    }
    for (int i = 0; i < n; ++i) { // +1 for
        while (i > 5) { // +1 while
            break;
        }
    }
    do { // +1 do
        --n;
    } while (n > 100);
    return n > 50 ? "big" : "huge"; // +1 ?:
}

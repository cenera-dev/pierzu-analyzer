// cyclomatic_complexity edge (C++): &&, ||, `and` and `or` count only inside the condition of an if, for, while,
// do or `?:`. A boolean that is stored, passed, returned or set in the init-statement of an `if` adds nothing.
// check = 10 -> Warning. (Counting them all would wrongly give 14.)
bool keep(bool value);

bool check(int a, int b, bool strict) {
    bool small = a < 10 && b < 10; // +0: stored
    keep(a > 0 || strict); // +0: passed
    if (bool both = a > 0 and b > 0; both) return true; // +1 if; the `and` is in the init-statement: +0
    if (small && strict) return false; // +1 if, +1 &&
    for (int i = 0; i < a && i < b; ++i) {} // +1 for, +1 &&
    while (a > b) a /= 2; // +1 while
    do { --b; } while (b > 5); // +1 do
    int sign = a < 0 || b < 0 ? -1 : 1; // +1 ?:, +1 ||
    return sign > 0 && a != b; // +0: returned
}

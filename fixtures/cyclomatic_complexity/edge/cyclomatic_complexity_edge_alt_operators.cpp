// cyclomatic_complexity edge (C++): the alternative tokens `and` / `or` count like `&&` / `||`; `not` adds nothing.
// allowed = 10 -> Warning.
bool allowed(bool a, bool b, bool c, bool d) {
    if (a and b and c) return true;    // +1 if, +2 and
    if (a or b or not c) return false; // +1 if, +2 or
    while (a && d or b) a = false;     // +1 while, +1 &&, +1 or
    return d;
}

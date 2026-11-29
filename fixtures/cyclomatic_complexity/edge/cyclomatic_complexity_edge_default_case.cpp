// cyclomatic_complexity edge (C++): each `case` with a value is +1; `default` is +0.
// route = 10 -> Warning. (Counting default would wrongly give 11.)
int route(int code) {
    switch (code) {
    case 1: return 10;
    case 2: return 20;
    case 3: return 30;
    case 4: return 40;
    case 5: return 50;
    case 6: return 60;
    case 7: return 70;
    case 8: return 80;
    case 9: return 90; // nine cases: +9
    default: return 0; // +0
    }
}

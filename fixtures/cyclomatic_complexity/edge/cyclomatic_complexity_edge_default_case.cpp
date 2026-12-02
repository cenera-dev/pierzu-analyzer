// cyclomatic_complexity edge (C++): a switch with a `case` that has a value is +1 once, whatever the number of
// cases; `default` is +0, so a switch with only `default` adds nothing.
// route = 10 -> Warning. (Counting each case would wrongly give 18; counting the default-only switch, 11.)
int route(int code, bool fast) {
    switch (code) { // +1 switch
    case 1: return 10;
    case 2: return 20;
    case 3: return 30;
    case 4: return 40;
    case 5: return 50;
    case 6: return 60;
    case 7: return 70;
    case 8: return 80;
    case 9: return 90;
    default: break; // +0
    }
    switch (code) { // +0: no case with a value
    default: break;
    }
    if (fast && code > 0 && code < 100) return 1; // +1 if, +2 &&
    if (code == 200 || code == 300 || code == 400) return 2; // +1 if, +2 ||
    while (code > 1000 && fast) code /= 2; // +1 while, +1 &&
    return 0;
}

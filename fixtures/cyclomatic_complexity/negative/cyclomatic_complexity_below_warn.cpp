// cyclomatic_complexity expected: no finding. grade = 9 (one below warn 10).
// Counted: 1 base + 8 marked below.
char grade(unsigned score) {
    if (score > 100) return '?'; // +1 if
    switch (score / 10) {
    case 10:          // +1
    case 9: return 'A'; // +1
    case 8: return 'B'; // +1
    case 7: return 'C'; // +1
    default: break;   // +0
    }
    if (score > 50 && score % 2 == 0) return 'E'; // +1 if, +1 &&
    else if (score > 40) return 'F'; // +1 if
    return 'G';
}

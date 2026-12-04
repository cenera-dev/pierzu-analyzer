// cyclomatic_complexity expected: no finding. grade = 9 (one below warn 10).
// Counted: 1 base + 8 marked below.
char grade(unsigned score) {
    if (score > 100 || score == 0) return '?'; // +1 if, +1 ||
    switch (score / 10) { // +1 switch
    case 10:
    case 9: return 'A';
    case 8: return 'B';
    case 7: return 'C';
    default: break;
    }
    if (score > 50 && score % 2 == 0) return 'E'; // +1 if, +1 &&
    else if (score > 40 && score < 45) return 'F'; // +1 if, +1 &&
    return score > 30 ? 'G' : 'H'; // +1 ?:
}

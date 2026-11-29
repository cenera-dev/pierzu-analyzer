// cyclomatic_complexity expected: opcode_name = 22 -> Error (above error 20).
// Counted: 1 base + 10 cases with a value + 11 more marked below. default is +0.
const char* opcode_name(int op, bool wide, bool is_signed) {
    const char* base = "unknown";
    switch (op) {
    case 0: base = "nop"; break;
    case 1: base = "load"; break;
    case 2: base = "store"; break;
    case 3: base = "add"; break;
    case 4: base = "sub"; break;
    case 5: base = "mul"; break;
    case 6: base = "div"; break;
    case 7: base = "jmp"; break;
    case 8: base = "call"; break;
    case 9: base = "ret"; break; // cases 0..9: +10
    default: break;              // +0
    }
    if (wide && is_signed) { // +1 if, +1 &&
        return "wide-signed";
    } else if (wide || is_signed) { // +1 if, +1 ||
        return "partial";
    }
    int n = op;
    while (n > 0 && n != 7) n /= 2; // +1 while, +1 &&
    for (int i = 0; i < n; ++i) { // +1 for
        if (i == 3 || i == 5 || i == 9) return "odd"; // +1 if, +2 ||
    }
    return base[0] == 'x' ? "x" : base; // +1 ?:
}

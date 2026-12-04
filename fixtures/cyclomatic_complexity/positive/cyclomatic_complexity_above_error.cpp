// cyclomatic_complexity expected: opcode_name = 21 -> Error (above error 20).
// Counted: 1 base + 1 for the switch (once, whatever the number of cases) + 19 more marked below.
const char* opcode_name(int op, bool wide, bool is_signed) {
    const char* base = "unknown";
    switch (op) { // +1 switch
    case 0: base = "nop"; break;
    case 1: base = "load"; break;
    case 2: base = "store"; break;
    case 3: base = "add"; break;
    case 4: base = "sub"; break;
    case 5: base = "mul"; break;
    case 6: base = "div"; break;
    case 7: base = "jmp"; break;
    case 8: base = "call"; break;
    case 9: base = "ret"; break;
    default: break;
    }
    if (wide && is_signed) { // +1 if, +1 &&
        return "wide-signed";
    } else if (wide || is_signed) { // +1 if, +1 ||
        return "partial";
    } else if (op > 200 && op % 2 == 0 && op != 250) { // +1 if, +2 &&
        return "high-even";
    } else if (op == 13 || op == 17 || op == 19) { // +1 if, +2 ||
        return "prime";
    }
    int n = op;
    while (n > 0 && n != 7 && n != 5) n /= 2; // +1 while, +2 &&
    for (int i = 0; i < n; ++i) { // +1 for
        if (i == 3 || i == 5 || i == 9) return "odd"; // +1 if, +2 ||
    }
    return base[0] == 'x' || base[0] == 'y' ? "x" : base; // +1 ?:, +1 ||
}

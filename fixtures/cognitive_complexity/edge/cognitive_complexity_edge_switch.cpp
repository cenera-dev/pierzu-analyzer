// cognitive_complexity edge (C++): a switch adds +1 + nesting once; its cases add nothing.
// eval = 15 -> Warning. (nN) = nesting level.
long eval(char op, long a, long b, bool checked) {
    long r = 0;
    switch (op) { // +1 switch (n0); six labels, +0
    case '+': r = a + b; break;
    case '-': r = a - b; break;
    case '*': r = a * b; break;
    case '/': r = a / b; break;
    case '%': r = a % b; break;
    default: r = 0;
    }
    if (checked) { // +1 if (n0)
        switch (r > 0) { // +2 switch (n1)
        case 0: return 0;
        default: break;
        }
        for (int i = 0; i < 3; ++i) { // +2 for (n1)
            switch (op) { // +3 switch (n2)
            case '/':
                if (b == 0) { // +4 if (n3, inside the switch body)
                    return 0;
                }
                break;
            default:
                return r;
            }
        }
    }
    while (a < 0 && b < 0) { // +1 while (n0), +1 &&
        break;
    }
    return r;
}

/* Functions that break the default rules, to see findings. */

int route(int kind, int a, int b, int c, int d, int e) {
    if (kind == 1) {
        for (int i = 0; i < a; i++) {
            while (b > 0) {
                if (c && d) {
                    b--;
                } else if (e || d) {
                    b -= 2;
                } else {
                    b = 0;
                }
            }
        }
    } else if (kind == 2) {
        return a > b ? a : b;
    } else if (kind == 3) {
        switch (c) {
        case 1: return 1;
        case 2: return 2;
        default: return 0;
        }
    }
    return 0;
}

int fine(int x) {
    return x + 1;
}

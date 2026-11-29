// cognitive_complexity expected: walk = 15 -> Warning (boundary: exactly at warn 15).
// Each comment shows the increment; (nN) = nesting level at that construct.
#include <vector>

int walk(const std::vector<int>& items, int limit) {
    int total = 0;
    for (int x : items) { // +1 for (n0)
        if (x > limit) { // +2 if (n1)
            while (total > 0) { // +3 while (n2)
                --total;
            }
        } else if (x == 0) { // +1 else if (flat)
            ++total;
        } else { // +1 else (flat)
            total += 2;
        }
    }
    if (total > 10) { // +1 if (n0)
        switch (total) { // +2 switch (n1); cases add nothing
        case 11: ++total; break;
        default: --total; break;
        }
    }
    do { // +1 do (n0)
        if (total < 0 || limit < 0) { // +2 if (n1), +1 for the || sequence
            break; // +0
        }
        --total;
    } while (total > 0);
    return total;
}

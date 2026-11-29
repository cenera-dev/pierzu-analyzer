// cognitive_complexity expected: no finding. settle = 14 (one below warn 15). (nN) = nesting level.
#include <utility>
#include <vector>

unsigned settle(const std::vector<std::pair<unsigned, bool>>& orders, unsigned cap) {
    unsigned filled = 0;
    for (const auto& [qty, urgent] : orders) { // +1 for (n0)
        if (urgent) { // +2 if (n1)
            switch (qty) { // +3 switch (n2)
            case 0: continue;
            default: filled += qty;
            }
        } else if (filled + qty <= cap) { // +1 else if
            filled += qty;
        }
        while (filled > cap) { // +2 while (n1)
            --filled;
        }
    }
    if (filled == 0 || cap == 0) { // +1 if (n0), +1 ||
        return 0;
    }
    auto clamp = [cap](unsigned v) {
        if (v > cap) return cap; // +2 if (n1, in lambda)
        else return v; // +1 else
    };
    return clamp(filled * 2);
}

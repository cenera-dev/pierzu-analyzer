// cognitive_complexity expected: tree::Node::depth = 20 -> Warning (above warn 15, below error 25).
// goto +1, recursion +1, catch and ?: are structural; try does not nest. (nN) = nesting level.
#include <vector>

namespace tree {
struct Node {
    std::vector<Node> kids;
    int val = 0;

    int depth(int max) const {
        if (kids.empty() && val > 0) { // +1 if (n0), +1 &&
            return 1;
        }
        int best = 0;
        for (const Node& k : kids) { // +1 for (n0)
            for (const Node& j : k.kids) { // +2 for (n1)
                if (j.val < 0 || j.val > max) { // +3 if (n2), +1 ||
                    goto done; // +1 goto
                } else if (j.val == max) { // +1 else if
                    break;
                }
            }
            int d = depth(max - 1); // +1 recursion
            try {
                best = d > best ? d : best; // +2 ?: (n1; the try body is not nested)
            } catch (...) { // +2 catch (n1)
                best = 0;
            }
        }
        while (best > max && max > 0 || best < 0) --best; // +1 while (n0), +2 (&& then ||)
    done:
        return best + (max > 0 ? 1 : 0); // +1 ?: (n0)
    }
};
}  // namespace tree

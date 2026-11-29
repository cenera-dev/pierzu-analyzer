// stubs positive (C++): each of the four marker words once, in line and block comments inside
// a function.
// Expected in `cache::Cache::evict`: 4 Info findings, lines 12, 14, 15 and 17.
#include <vector>

namespace cache {
class Cache {
public:
    void evict();
    std::vector<unsigned long> items;
};
void Cache::evict() {  // TODO: use an LRU policy
    if (!items.empty()) {
        items.erase(items.begin());  // FIXME: O(n) on every eviction
        /* XXX this assumes items are sorted by age */
    }
    // HACK: shrink so the benchmark stays under its memory budget
    items.shrink_to_fit();
}
}  // namespace cache

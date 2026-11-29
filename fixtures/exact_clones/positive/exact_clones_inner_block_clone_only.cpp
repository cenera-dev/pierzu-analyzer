// exact_clones positive (C++, maximality, other side): the function bodies differ, but their `while`
// blocks are identical. The inner blocks are the clone.
// Expected: group of 2 -> Warnings at lines 7 and 25 (value 2), units `drain_queue` and `drain_backlog`.
#include <vector>
unsigned drain_queue(std::vector<unsigned>& queue, unsigned limit) {
    unsigned processed = 0;
    while (!queue.empty()) {
        unsigned item = queue.back();
        queue.pop_back();
        if (item > limit) {
            queue.insert(queue.begin(), item - limit);
            continue;
        }
        processed += item;
        if (processed > limit * 10 || queue.size() > 100) {
            queue.resize(queue.size() / 2);
            break;
        }
    }
    return processed;
}
bool drain_backlog(std::vector<unsigned>& queue, unsigned limit) {
    unsigned processed = 0;
    auto before = queue.size();
    while (!queue.empty()) {
        unsigned item = queue.back();
        queue.pop_back();
        if (item > limit) {
            queue.insert(queue.begin(), item - limit);
            continue;
        }
        processed += item;
        if (processed > limit * 10 || queue.size() > 100) {
            queue.resize(queue.size() / 2);
            break;
        }
    }
    return processed > 0 && queue.size() < before;
}

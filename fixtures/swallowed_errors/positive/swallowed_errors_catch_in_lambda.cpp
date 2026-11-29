// swallowed_errors positive (C++): lambdas are not units, so an empty catch inside a lambda belongs to
// the enclosing function.
// Expected: 1 Warning on line 11 (the catch clause) in `jobs::run_all`.
#include <functional>
#include <vector>

namespace jobs {
void run_all(const std::vector<std::function<void()>>& tasks) {
    auto run = [](const std::function<void()>& task) {
        try { task(); }
        catch (...) {}
    };
    for (const auto& t : tasks) {
        run(t);
    }
}
}  // namespace jobs

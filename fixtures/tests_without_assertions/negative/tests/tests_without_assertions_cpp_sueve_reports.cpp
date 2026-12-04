// tests_without_assertions negative: sueve's own tests fail through `report_failure` and `FailureBuilder`, which count
// as assertions, and skip through `report_skip` and `SkipBuilder`, which skip the test; also with a namespace before.
// Expected: no finding.
#include <source_location>
#define TEST(suite, name) void suite##_##name()

namespace sueve {
struct Message {};
struct CheckResult {
    bool passed;
    const char* message;
};
void report_failure(std::source_location where, bool fatal, const char* text);
void report_skip(std::source_location where, const char* reason);
struct FailureBuilder {
    FailureBuilder(const CheckResult& check, std::source_location where, bool fatal);
    void operator=(const Message& message);
};
struct SkipBuilder {
    SkipBuilder(std::source_location where, const char* reason);
    void operator=(const Message& message);
};
}  // namespace sueve

using sueve::FailureBuilder;
using sueve::Message;
using sueve::SkipBuilder;

bool in_nested_run = false;

TEST(Reports, Fails) {
    if (in_nested_run) {
        sueve::report_failure(std::source_location::current(), false, "first");
    }
}

TEST(Reports, Skips) {
    if (in_nested_run) {
        sueve::report_skip(std::source_location::current(), "reason");
    }
}

TEST(Reports, UsesTheFailureBuilder) {
    if (in_nested_run) {
        const sueve::CheckResult check{false, "check"};
        FailureBuilder(check, std::source_location::current(), false) = Message();
    }
}

TEST(Reports, UsesTheSkipBuilder) {
    if (in_nested_run) {
        SkipBuilder(std::source_location::current(), "reason") = Message();
    }
}

// swallowed_errors negative (C++): catch clauses that log, rethrow or return a value are not empty.
// Expected: no findings.
#include <cstdio>
#include <stdexcept>
int parse(const char* text);

int parse_logged(const char* text) {
    try {
        return parse(text);
    } catch (const std::invalid_argument& e) {
        std::fprintf(stderr, "bad input: %s\n", e.what());
    } catch (...) {
        throw;
    }
    return 0;
}

int parse_default(const char* text) {
    try {
        return parse(text);
    } catch (const std::out_of_range&) {
        return -1;
    }
}

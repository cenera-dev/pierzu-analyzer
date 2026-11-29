// stubs negative (C++): a marker comment and a stub `throw` inside a Google Test `TEST(...)` body
// are test code, so they are excluded.
// Expected: no findings.
#include <stdexcept>

TEST(Export, HandlesEmptyInput) {
    // TODO: cover the error path
    throw std::logic_error("not implemented");
}

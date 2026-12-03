// fake_implementations negative (C++): a file named `*_test.cpp` is test code, so its helpers are not checked.
// Expected: no findings.

struct Order {};

int fake_total(const Order& order) { return 42; }

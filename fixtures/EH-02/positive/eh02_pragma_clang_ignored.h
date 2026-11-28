// EH-02 positive: `#pragma clang diagnostic ignored "..."` is a Warning.
// Expected: Warning on line 4.
#pragma once
#pragma clang diagnostic ignored "-Wshadow"

int f();

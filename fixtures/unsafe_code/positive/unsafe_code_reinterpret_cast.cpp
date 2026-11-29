// unsafe_code positive: `reinterpret_cast` is a Warning.
// Expected: Warning on line 4, unit as_bytes.
const char* as_bytes(const int* p) {
    return reinterpret_cast<const char*>(p);
}

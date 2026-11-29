// unsafe_code positive: every C-style cast `(T)x` is a Warning, also to a numeric type.
// Expected: Warning on lines 4 and 5, unit truncate.
int truncate(double d, const void* p) {
    const char* c = (const char*)p;
    return (int)d + c[0];
}

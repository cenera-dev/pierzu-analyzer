// EH-01 positive: `const_cast` is a Warning.
// Expected: Warning on line 4, unit writable.
char* writable(const char* s) {
    return const_cast<char*>(s);
}

// swallowed_errors negative (C++): `(void)x` on a variable or parameter (the "unused" idiom) does not
// discard a call's result. A call whose result is used is fine too.
// Expected: no findings.
int compute(int seed);

int run(int argc, char** argv) {
    (void)argc;
    (void)argv;
    int unused = 0;
    (void)unused;
    int value = compute(3);
    return value;
}

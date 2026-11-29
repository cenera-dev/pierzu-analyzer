// swallowed_errors negative (C++): an empty catch and a `(void)call()` inside a Google Test `TEST(...)`
// body are test code, so they are excluded.
// Expected: no findings.
void save(const char* path);
int flush_all();

TEST(Store, SaveDoesNotThrow) {
    try {
        save("x.bin");
    } catch (...) {}
    (void)flush_all();
}

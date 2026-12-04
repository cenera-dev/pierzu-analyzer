// swallowed_errors positive (C++): an ignored macro in a `(void)` statement changes nothing.
// Expected: 1 Info on line 6 in `drain`.
int send(int byte);

MYLIB_API void drain() {
    (void)MYLIB_NOTHROW send(1);
}

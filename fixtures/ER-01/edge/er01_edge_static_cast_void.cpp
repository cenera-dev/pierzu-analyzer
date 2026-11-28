// ER-01 edge (C++, not named in the spec): `static_cast<void>(call())` also discards a result,
// but the rule names only the C-style `(void)call(...)` form. Conservative choice: not reported.
// Expected: no findings.
int flush_all();

void shutdown() {
    static_cast<void>(flush_all());
}

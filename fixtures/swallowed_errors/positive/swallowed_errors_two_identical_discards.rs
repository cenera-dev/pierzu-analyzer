// swallowed_errors positive: the same discarded call twice in one function is two findings
// (their fingerprints differ by the occurrence index #0 / #1).
// Expected: 2 Warnings in `reset`, on lines 7 and 8.
use std::fs;

pub fn reset() {
    let _ = fs::remove_file("app.lock");
    let _ = fs::remove_file("app.lock");
}

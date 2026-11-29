// swallowed_errors positive: `let _ = <call>;` discards the Result of a function call.
// Expected: 1 Warning on line 6 in `cleanup`.
use std::fs;

pub fn cleanup(path: &str) {
    let _ = fs::remove_file(path);
}

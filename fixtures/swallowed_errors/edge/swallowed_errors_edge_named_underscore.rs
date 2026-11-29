// swallowed_errors edge: `let _guard = <call>;` is a named binding (the value lives to the end of
// the scope), not a discard. Only the bare `_` pattern counts.
// Expected: no findings.
use std::sync::Mutex;

pub fn bump(counter: &Mutex<u32>) {
    let _guard = counter.lock();
    let _unused = std::fs::remove_file("stale.lock");
}

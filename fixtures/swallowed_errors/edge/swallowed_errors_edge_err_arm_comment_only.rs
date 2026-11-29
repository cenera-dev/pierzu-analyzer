// swallowed_errors edge (no counting rule for it): an `Err(_)` arm or `if let Err(_)` block that holds only
// a comment. The counting rule says the body must be `{}`; a comment-only block is not `{}`, and the
// comment documents the intent. Conservative choice (fewer findings): not reported.
// Expected: no findings.

pub fn try_remove(path: &str) {
    match std::fs::remove_file(path) {
        Ok(()) => (),
        Err(_) => {
            // the file may already be gone
        }
    }
    if let Err(_) = std::fs::remove_dir(path) { /* best effort */ }
}

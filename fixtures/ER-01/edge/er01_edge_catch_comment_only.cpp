// ER-01 edge (C++, not named in the spec): a catch body that holds only a comment. The spec says
// "empty body"; a body with a comment is not empty, and the comment documents the intent.
// Conservative choice (fewer findings): not reported. Mirrors er01_edge_err_arm_comment_only.rs.
// Expected: no findings.
void remove_file(const char* path);

void try_remove(const char* path) {
    try {
        remove_file(path);
    } catch (...) {
        // the file may already be gone
    }
}

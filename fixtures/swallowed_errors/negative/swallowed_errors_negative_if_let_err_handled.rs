// swallowed_errors negative: `if let Err(..) = <expr>` with a non-empty block handles the error.
// Expected: no findings.

pub fn save(data: &[u8]) {
    if let Err(e) = std::fs::write("out.bin", data) {
        eprintln!("save failed: {e}");
    }
    if let Err(_) = std::fs::write("backup.bin", data) {
        eprintln!("backup failed");
    }
}

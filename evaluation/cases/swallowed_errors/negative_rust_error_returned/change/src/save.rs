pub fn save(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    match std::fs::write(path, text) {
        Ok(()) => Ok(()),
        Err(error) => Err(error),
    }
}

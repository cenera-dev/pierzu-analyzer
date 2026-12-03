pub fn save(path: &std::path::Path, text: &str) {
    let _ = std::fs::write(path, text);
}

// swallowed_errors negative: `Err` arms that bind the error or produce a value (body is not `{}` / `()`).
// Expected: no findings.

pub fn load(path: &str) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            String::new()
        }
    }
}

pub fn load_quiet(path: &str) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => String::new(),
    }
}

pub fn load_or_log(path: &str) {
    match std::fs::read_to_string(path) {
        Ok(_) => {}
        Err(e) => eprintln!("{e}"),
    }
}

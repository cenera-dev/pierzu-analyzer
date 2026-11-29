// swallowed_errors positive: a match arm `Err(_) => {}` ignores the error.
// Expected: 1 Warning on line 8 (the arm) in `read_config`.

pub fn read_config(path: &str) -> String {
    let mut text = String::new();
    match std::fs::read_to_string(path) {
        Ok(t) => text = t,
        Err(_) => {}
    }
    text
}

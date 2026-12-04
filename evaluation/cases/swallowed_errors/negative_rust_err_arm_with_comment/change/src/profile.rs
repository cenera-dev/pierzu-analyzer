pub fn default_theme() -> String {
    "light".to_owned()
}

pub fn theme(path: &std::path::Path) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text.trim().to_owned(),
        Err(_) => {
            // No profile file yet: a new user gets the default theme.
            default_theme()
        }
    }
}

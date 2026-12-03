pub struct Settings {
    pub workers: usize,
}

pub fn apply(settings: &mut Settings, key: &str, value: &str) {
    if key == "workers" {
        match value.parse::<usize>() {
            Ok(workers) => settings.workers = workers,
            Err(_) => {}
        }
    }
}

use std::sync::Mutex;

pub struct Counter {
    pub value: Mutex<u64>,
    pub log: Mutex<Vec<String>>,
}

impl Counter {
    pub fn record(&self, entry: &str) -> Result<(), String> {
        let _guard = self.value.lock().map_err(|error| error.to_string())?;
        self.log.lock().map_err(|error| error.to_string())?.push(entry.to_owned());
        Ok(())
    }
}

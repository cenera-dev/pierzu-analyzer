pub struct Config {
    pub port: u16,
    pub host: String,
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.port == 0 {
            return Err("port must not be 0".to_owned());
        }
        todo!()
    }
}

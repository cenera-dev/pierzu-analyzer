// panicking_shortcuts positive: `.expect(...)` documents intent but still panics.
// Expected: 1 Info on line 9 in `Config::port` (inherent impl).
pub struct Config {
    raw_port: String,
}

impl Config {
    pub fn port(&self) -> u16 {
        self.raw_port.parse().expect("port must be a number")
    }
}

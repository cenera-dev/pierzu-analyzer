// fake_implementations edge: what the rule leaves out (the reading that reports less): a destructured parameter,
// a negative number, an empty body, `Some(..)` of a literal, a body with a second statement that reads the
// parameter, an `extern` function (foreign code sets its signature), a function or an `impl` block that allows
// unused code, and `default()` of a module.
// Expected: no findings.

pub struct Settings;

mod config {
    pub fn default() -> super::Settings {
        super::Settings
    }
}

pub fn origin((x, y): (i32, i32)) -> i32 {
    0
}

pub fn missing(code: u32) -> i32 {
    -1
}

pub fn on_event(event: u32) {}

pub fn fallback(code: u32) -> Option<u32> {
    Some(0)
}

pub fn checked(code: u32) -> u32 {
    let _ = code;
    0
}

pub extern "C" fn on_progress(done: u32) -> i32 {
    0
}

#[allow(unused_variables)]
pub fn hook(event: u32) -> bool {
    true
}

pub fn settings(name: &str) -> Settings {
    config::default()
}

#[allow(unused_variables)]
impl Settings {
    pub fn cost(&self, order: u32) -> u32 {
        0
    }
}

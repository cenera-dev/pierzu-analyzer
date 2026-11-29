// panicking_shortcuts edge: `unwrap_or`, `unwrap_or_else` and `unwrap_or_default` never panic.
// Expected: no findings.

pub fn settings(port: Option<u16>, host: Option<String>, retries: Result<u8, String>) -> (u16, String, u8) {
    let p = port.unwrap_or(8080);
    let h = host.unwrap_or_else(|| String::from("localhost"));
    let r = retries.unwrap_or_default();
    (p, h, r)
}

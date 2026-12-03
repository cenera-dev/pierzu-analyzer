pub fn fetch(attempt: impl Fn() -> Result<String, String>) -> Result<String, String> {
    let mut last_error = String::new();
    for _ in 0..3 {
        // TODO: wait longer after each timeout
        match attempt() {
            Ok(body) => return Ok(body),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

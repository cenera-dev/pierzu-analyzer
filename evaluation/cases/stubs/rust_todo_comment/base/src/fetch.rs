pub fn fetch(attempt: impl Fn() -> Result<String, String>) -> Result<String, String> {
    attempt()
}

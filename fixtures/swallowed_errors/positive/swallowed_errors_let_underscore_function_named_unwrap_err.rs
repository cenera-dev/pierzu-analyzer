// swallowed_errors positive: only a method call ending in `.unwrap_err()` is a check; a function of that name is a
// call like any other. Expected: 1 Warning on line 10 in `retry`.
mod checks {
    pub fn unwrap_err(result: Result<(), String>) -> Result<(), String> {
        result
    }
}

pub fn retry(result: Result<(), String>) {
    let _ = checks::unwrap_err(result);
}

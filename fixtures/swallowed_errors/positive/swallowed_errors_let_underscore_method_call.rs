// swallowed_errors positive: `let _ = <method call>;` discards the Result of a method call.
// Expected: 1 Warning on line 9 in `Logger::close` (inherent impl).
pub struct Logger {
    file: std::fs::File,
}

impl Logger {
    pub fn close(&mut self) {
        let _ = self.file.sync_all();
    }
}

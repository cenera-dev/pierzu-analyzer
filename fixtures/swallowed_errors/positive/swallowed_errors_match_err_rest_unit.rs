// swallowed_errors positive: a match arm `Err(..) => ()` ignores the error. The `Ok(()) => ()` arm is fine.
// Expected: 1 Warning on line 11 (the `Err` arm) in `<Store as Drop>::drop` (trait impl).
pub struct Store {
    path: String,
}

impl Drop for Store {
    fn drop(&mut self) {
        match std::fs::remove_file(&self.path) {
            Ok(()) => (),
            Err(..) => (),
        }
    }
}

// panicking_shortcuts positive: the `panic!` macro.
// Expected: 1 Warning on line 8 in `<Level as Default>::default` (trait impl).
pub enum Level { Low, High }

impl Default for Level {
    fn default() -> Self {
        if cfg!(debug_assertions) {
            panic!("Level has no default in debug builds");
        }
        Level::Low
    }
}

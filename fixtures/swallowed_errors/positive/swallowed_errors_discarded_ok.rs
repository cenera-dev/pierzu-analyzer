// swallowed_errors positive: an expression statement `<expr>.ok();` discards the error.
// Expected: 1 Warning on line 6 in `flush_all`.
use std::io::Write;

pub fn flush_all(out: &mut impl Write) {
    out.flush().ok();
}

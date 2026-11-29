// swallowed_errors positive: `let _ = <expr>?;` (a `try_expression`) throws the Ok value away.
// Expected: 1 Warning on line 6 in `check`. `validate` has no finding.
use std::io;

pub fn check(input: &str) -> io::Result<()> {
    let _ = validate(input)?;
    Ok(())
}

fn validate(input: &str) -> io::Result<usize> {
    Ok(input.len())
}

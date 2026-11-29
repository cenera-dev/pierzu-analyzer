// skipped_tests edge: attribute order does not matter (`#[ignore]` written before `#[test]`).
// Expected: Warning on line 5.
#[cfg(test)]
mod tests {
    #[ignore]
    #[test]
    fn slow() {}
}

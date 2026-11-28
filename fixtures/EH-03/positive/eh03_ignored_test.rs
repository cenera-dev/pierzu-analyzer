// EH-03 positive: a `#[test]` function with `#[ignore]` is a Warning.
// Expected: Warning on line 6 (the `#[ignore]` attribute), unit eh03_ignored_test.
#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn slow() {
        assert_eq!(1 + 1, 2);
    }
}

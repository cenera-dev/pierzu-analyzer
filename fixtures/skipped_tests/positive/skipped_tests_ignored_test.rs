// skipped_tests positive: a `#[test]` function with `#[ignore]` is a Warning.
// Expected: Warning on line 6 (the `#[ignore]` attribute), unit skipped_tests_ignored_test.
#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn slow() {
        assert_eq!(1 + 1, 2);
    }
}

// skipped_tests negative: comments that do not match `^\s*//\s*#\[(tokio::)?test\]`.
// Expected: no finding.
#[cfg(test)]
mod tests {
    // see #[test] below
    // #[test_case(1)]
    // #[rstest]
    // #[tokio::test(flavor = "multi_thread")]
    /* #[test] */
    /// #[test]
    #[test]
    fn real() {}
}

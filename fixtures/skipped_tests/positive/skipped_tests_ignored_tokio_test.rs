// skipped_tests positive: an ignored `#[tokio::test]` is a Warning.
// Expected: Warning on line 6.
#[cfg(test)]
mod tests {
    #[tokio::test]
    #[ignore]
    async fn fetches() {
        assert!(true);
    }
}

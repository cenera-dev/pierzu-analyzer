// skipped_tests negative: tests that run. Expected: no finding.
#[cfg(test)]
mod tests {
    #[test]
    fn runs() {
        assert!(true);
    }

    #[tokio::test]
    async fn runs_async() {}
}

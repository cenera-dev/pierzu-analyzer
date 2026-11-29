// skipped_tests edge: any attribute whose last path segment is `test` makes a test function.
// Expected: Warning on line 6.
#[cfg(test)]
mod tests {
    #[async_std::test]
    #[ignore]
    async fn slow() {}
}

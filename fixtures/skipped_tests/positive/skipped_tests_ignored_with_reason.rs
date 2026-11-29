// skipped_tests positive: `#[ignore = "reason"]` is a Warning (the message carries the reason).
// Expected: Warning on line 6.
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "needs network"]
    fn downloads() {
        assert!(true);
    }
}

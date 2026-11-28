// EH-02 positive: lint suppressions also count in test code.
// Expected: Warning on line 5, unit eh02_in_test_code.
#[cfg(test)]
mod tests {
    #[allow(unused_variables)]
    #[test]
    fn t() {
        let x = 1;
    }
}

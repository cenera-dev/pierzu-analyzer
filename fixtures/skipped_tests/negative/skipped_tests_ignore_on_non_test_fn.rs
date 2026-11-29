// skipped_tests negative: `#[ignore]` on a function that is not a test. Expected: no finding.
#[cfg(test)]
mod tests {
    #[ignore]
    fn helper() -> u8 {
        1
    }
}

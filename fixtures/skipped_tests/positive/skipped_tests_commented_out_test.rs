// skipped_tests positive: commented-out test attributes inside test code are Warnings.
// Expected: Warning on line 5 and Warning on line 10.
#[cfg(test)]
mod tests {
    // #[test]
    // fn old() {
    //     assert!(false);
    // }

    //#[tokio::test]
    // async fn older() {}

    #[test]
    fn current() {}
}

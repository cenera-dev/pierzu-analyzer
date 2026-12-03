// skipped_tests positive: an `#[rstest]` function is a test, so with `#[ignore]` it is a Warning, as a `#[test]`
// function.
// Expected: Warning on line 5 (the `#[ignore]` attribute), unit skipped_tests_ignored_rstest.
#[rstest]
#[ignore]
fn slow() {
    assert_eq!(1 + 1, 2);
}

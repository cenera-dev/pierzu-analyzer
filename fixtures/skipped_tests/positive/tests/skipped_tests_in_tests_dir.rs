// skipped_tests positive: every file under tests/ is test code, top level included.
// Expected: Warning on line 4 (`#[ignore]`) and Warning on line 9 (commented-out test).
#[test]
#[ignore]
fn slow() {
    assert!(true);
}

    // #[test]
// fn old() {}

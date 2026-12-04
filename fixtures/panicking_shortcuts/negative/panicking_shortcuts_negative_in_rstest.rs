// panicking_shortcuts negative: an `#[rstest]` function is test code, as a `#[test]` function.
// Expected: no findings.

#[rstest]
fn parses() {
    let n: u32 = "7".parse().unwrap();
    let _ = n;
}

#[rstest::rstest]
fn reads() {
    std::fs::read("x").expect("read");
}

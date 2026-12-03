// tests_without_assertions positive: a test in a `tests/` folder that checks nothing.
// Expected: Info on line 7 (the test attribute).
fn parse(text: &str) -> Option<u32> {
    text.parse().ok()
}

#[test]
fn parses_a_number() {
    let parsed = parse("12");
    drop(parsed);
}

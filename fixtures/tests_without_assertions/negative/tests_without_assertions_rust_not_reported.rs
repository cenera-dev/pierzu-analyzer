// tests_without_assertions negative: a skipped test (that is `skipped_tests`), an empty test (that is `stubs`), a
// test helper and production code are not reported.
// Expected: no finding.
fn run() -> u32 {
    1
}

fn production_without_assertion() {
    run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "slow"]
    fn ignored() {
        run();
    }

    #[rstest]
    #[ignore]
    fn ignored_case() {
        run();
    }

    #[test]
    fn empty() {}

    #[test]
    fn only_a_comment() {
        // Written later.
    }

    fn helper_without_assertion() {
        run();
    }
}

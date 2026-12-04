// tests_without_assertions edge cases in Rust.
// - An assertion in a nested function does not count for the test around it: reported (line 27).
// - A helper that asserts through another helper of the file counts, at any depth: not reported (line 35).
// - `.unwrap_or(..)` does not panic: reported (line 40).
// - A function defined in another file whose name starts with `assert`, or with the word `check`, `expect` or `verify`,
//   counts: not reported (lines 45 and 50).
// - `checkout` does not start with the word `check`: reported (line 55).
// Expected: Info on lines 27, 40 and 55 (the test attributes).
fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    text.parse()
}

fn parses_to(text: &str, value: u32) {
    assert_eq!(parse(text), Ok(value));
}

fn both_parse(first: &str, second: &str) {
    parses_to(first, 1);
    parses_to(second, 2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{assert_parses, checkout, verify_parsed};

    #[test]
    fn has_a_nested_function_that_asserts() {
        fn check() {
            assert!(parse("1").is_ok());
        }
        parse("1").ok();
    }

    #[test]
    fn calls_a_helper_of_a_helper() {
        both_parse("1", "2");
    }

    #[test]
    fn unwraps_with_a_default() {
        parse("x").unwrap_or(0);
    }

    #[test]
    fn calls_an_assertion_from_another_file() {
        assert_parses("1");
    }

    #[test]
    fn calls_a_check_from_another_file() {
        verify_parsed("2");
    }

    #[test]
    fn calls_a_function_that_is_not_a_check() {
        checkout("3");
    }
}

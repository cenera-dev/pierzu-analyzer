// tests_without_assertions negative: each test has one assertion the rule knows.
// Expected: no finding.
fn parse(text: &str) -> Result<u32, std::num::ParseIntError> {
    text.parse()
}

fn divide(a: u32, b: u32) -> u32 {
    a / b
}

fn parses_to(text: &str, value: u32) {
    assert_eq!(parse(text), Ok(value));
}

fn parses_as<T: std::str::FromStr>(text: &str) {
    text.parse::<T>().ok().unwrap();
}

macro_rules! parses_to_value {
    ($text:expr, $value:expr) => {
        assert_eq!(parse($text), Ok($value))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asserts() {
        assert!(parse("1").is_ok());
    }

    #[test]
    fn asserts_with_a_path() {
        pretty_assertions::assert_ne!(parse("1"), Ok(2));
    }

    #[test]
    fn asserts_in_debug_builds() {
        debug_assert!(parse("1").is_ok());
    }

    #[test]
    fn asserts_a_property() {
        prop_assert_eq!(parse("1"), Ok(1));
    }

    #[test]
    fn panics() {
        if parse("x").is_ok() {
            panic!("parsed letters");
        }
    }

    #[test]
    fn reaches_no_other_branch() {
        match parse("1") {
            Ok(_) => {}
            Err(_) => unreachable!(),
        }
    }

    #[test]
    fn unwraps() {
        parse("1").unwrap();
    }

    #[test]
    fn expects() {
        parse("1").expect("a number");
    }

    #[test]
    fn unwraps_an_error() {
        parse("x").unwrap_err();
    }

    #[test]
    fn returns_the_error() -> Result<(), std::num::ParseIntError> {
        parse("1")?;
        Ok(())
    }

    #[test]
    #[should_panic]
    fn divides_by_zero() {
        divide(1, 0);
    }

    #[test]
    fn asserts_in_a_closure() {
        let check = |text| assert!(parse(text).is_ok());
        check("1");
    }

    #[test]
    fn asserts_in_a_block() {
        {
            let value = parse("2");
            assert_eq!(value, Ok(2));
        }
    }

    #[test]
    fn unwraps_in_a_macro() {
        println!("{}", parse("3").unwrap());
    }

    #[test]
    fn calls_a_helper_that_asserts() {
        parses_to("4", 4);
    }

    #[test]
    fn calls_a_macro_that_asserts() {
        parses_to_value!("5", 5);
    }

    #[tokio::test]
    async fn asserts_later() {
        assert_eq!(parse("6"), Ok(6));
    }

    #[rstest]
    fn asserts_one_case() {
        assert_eq!(parse("7"), Ok(7));
    }

    #[test]
    fn ensures_with_anyhow() -> anyhow::Result<()> {
        anyhow::ensure!(parse("8") == Ok(8), "not eight");
        Ok(())
    }

    #[test]
    fn returns_an_error() -> Result<(), String> {
        if parse("9").is_err() {
            return Err("not a number".to_owned());
        }
        Ok(())
    }

    #[test]
    fn calls_a_generic_helper() {
        parses_as::<u32>("11");
    }

    #[test]
    fn returns_an_error_of_its_own_type() -> Fallible<()> {
        parse("12")?;
        Ok(())
    }

    #[test]
    fn is_not_written_yet() {
        parse("10");
        todo!();
    }
}

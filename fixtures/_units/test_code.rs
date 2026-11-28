// Test code: `#[cfg(test)]` items and functions with a test attribute.
fn production() {}

#[test]
fn a_test() {}

/// Doc comments above the attribute don't hide it.
#[tokio::test]
async fn an_async_test() {}

#[rstest::test]
fn a_test_from_another_framework() {}

#[test_case(1)]
fn not_a_test_attribute(_: u32) {}

#[cfg(not(test))]
fn compiled_outside_tests() {}

#[cfg(test)]
fn test_helper() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn helper_in_test_module() {}

    #[test]
    fn checks() {
        production();
    }
}

#[cfg(test)]
impl Clock {
    fn fake() {}
}

mod only_under_test {
    #![cfg(test)]

    fn inner() {}
}

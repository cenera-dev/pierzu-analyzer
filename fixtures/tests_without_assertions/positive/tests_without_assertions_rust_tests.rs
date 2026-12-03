// tests_without_assertions positive: tests that run code and check nothing.
// A test named after the function it tests is no helper: `calls_total_only` checks nothing.
// Expected: Info on lines 16, 22, 27, 33 and 43 (the first attribute of each test).
fn total(prices: &[u32]) -> u32 {
    prices.iter().sum()
}

fn print_total(prices: &[u32]) {
    println!("{}", total(prices));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_prices() {
        let sum = total(&[1, 2]);
        println!("{sum}");
    }

    #[tokio::test]
    async fn adds_prices_later() {
        total(&[3]);
    }

    #[rstest]
    fn adds_one_price() {
        let prices = vec![4];
        total(&prices);
    }

    #[test]
    fn calls_a_helper_that_checks_nothing() {
        print_total(&[5, 6]);
    }

    #[test]
    fn total() {
        assert_eq!(super::total(&[]), 0);
    }

    #[test]
    fn calls_total_only() {
        super::total(&[1]);
    }
}

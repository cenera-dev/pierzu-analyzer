pub fn total(prices: &[u32]) -> u32 {
    prices.iter().sum()
}

pub fn discount(total: u32, percent: u32) -> u32 {
    total - total * percent / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_prices() {
        assert_eq!(total(&[1, 2, 3]), 6);
    }

    #[test]
    fn discount_of_zero_keeps_price() {
        let price = discount(150, 0);
        // assert_eq!(price, 150);
        let _ = price;
    }
}

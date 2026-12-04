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
    fn applies_discount() {
        let price = discount(200, 10);
        println!("discounted price: {price}");
    }
}

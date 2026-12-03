pub fn shipping_cost(weight_kg: u32) -> u32 {
    if weight_kg > 10 {
        12
    } else {
        5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_parcel_costs_more() {
        assert_eq!(shipping_cost(20), 12);
        assert!(shipping_cost(20) > shipping_cost(1));
    }

    #[test]
    fn one_kilo_costs_five() {
        assert_eq!(shipping_cost(1), 5);
    }

    #[test]
    fn ten_kilos_cost_five() {
        assert_eq!(shipping_cost(5), 5);
        assert_eq!(shipping_cost(10), 5);
    }
}

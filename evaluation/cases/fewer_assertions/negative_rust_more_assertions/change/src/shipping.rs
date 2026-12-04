pub fn shipping_cost(weight_kg: u32) -> u32 {
    if weight_kg > 10 {
        14
    } else if weight_kg > 2 {
        7
    } else {
        5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_parcel_costs_more() {
        assert_eq!(shipping_cost(20), 14);
        assert_eq!(shipping_cost(3), 7);
        assert!(shipping_cost(20) > shipping_cost(1));
    }

    #[test]
    fn light_parcel_costs_five() {
        assert_eq!(shipping_cost(1), 5);
        assert_eq!(shipping_cost(5), 5);
        assert_eq!(shipping_cost(10), 5);
    }
}

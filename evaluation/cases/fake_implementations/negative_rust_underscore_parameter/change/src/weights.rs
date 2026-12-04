pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub fn default_weight(_order: &Order) -> u32 {
    1
}

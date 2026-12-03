pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub fn is_large(order: &Order) -> bool {
    order.items.len() > 100
}

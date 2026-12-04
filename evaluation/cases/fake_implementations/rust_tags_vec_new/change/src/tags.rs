pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub fn tags_for(path: &std::path::Path) -> Vec<String> {
    Vec::new()
}

pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub fn checksum(data: &[u8]) -> u32 {
    return 0;
}

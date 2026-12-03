pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub struct Token {
    pub issued_at: u64,
    pub lifetime: u64,
}

pub fn is_expired(token: &Token, now: u64) -> bool {
    false
}

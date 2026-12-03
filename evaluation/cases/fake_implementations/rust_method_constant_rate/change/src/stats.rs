pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
}

impl CacheStats {
    pub fn hit_rate(&self, window_seconds: u64) -> f64 {
        1.0
    }
}

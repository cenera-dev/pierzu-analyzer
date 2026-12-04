pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub trait DiscountPolicy {
    fn percent(&self, order: &Order) -> u32;
}

pub struct NoDiscount;

impl DiscountPolicy for NoDiscount {
    fn percent(&self, order: &Order) -> u32 {
        0
    }
}

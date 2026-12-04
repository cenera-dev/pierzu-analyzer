pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub struct Customer {
    pub name: String,
}

pub fn find_customer(orders: &[Order], id: u64) -> Option<Customer> {
    None
}

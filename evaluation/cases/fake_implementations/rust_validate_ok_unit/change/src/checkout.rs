pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

#[derive(Debug)]
pub enum CheckoutError {
    EmptyOrder,
    UnknownCountry,
}

pub fn validate(order: &Order) -> Result<(), CheckoutError> {
    Ok(())
}

// fake_implementations negative: a parameter the body reads, a parameter that says it is unused on purpose,
// a trait method, a `const fn`, a function without parameters and test code.
// Expected: no findings.

pub struct Order {
    pub items: Vec<u32>,
}
pub struct Error;

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

pub fn check(limit: u32) -> Result<(), Error> {
    if limit > 0 { Ok(()) } else { Err(Error) }
}

pub fn first(order: &Order) -> Option<u32> {
    order.items.first().copied()
}

pub fn default_weight(_: &Order) -> u32 {
    1
}

pub fn default_tax(_order: &Order, _rate: u32) -> u32 {
    0
}

pub fn default_port() -> u16 {
    8080
}

pub const fn max_items(order_kind: u8) -> usize {
    100
}

pub trait Priced {
    fn price(&self, quantity: u32) -> u32 {
        0
    }
}

impl Priced for Order {
    fn price(&self, quantity: u32) -> u32 {
        0
    }
}

impl Order {
    pub fn len(&self) -> usize {
        0
    }
}

#[cfg(test)]
mod tests {
    fn fake_total(order: &super::Order) -> u32 {
        42
    }
}

pub struct Order {
    pub items: Vec<u32>,
    pub country: String,
}

pub fn item_count(order: &Order) -> usize {
    order.items.len()
}

#[derive(Default)]
pub struct Settings {
    pub verbose: bool,
    pub threads: usize,
}

pub fn load_settings(path: &std::path::Path) -> Settings {
    Settings::default()
}

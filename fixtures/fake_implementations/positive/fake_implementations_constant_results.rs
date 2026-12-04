// fake_implementations positive: each function returns one constant and never reads a named parameter.
// Expected: 1 Info at the name of each function.

pub struct Order;
pub struct Report {}
pub struct Error;

pub fn shipping_cost(order: &Order) -> u32 {
    0
}

pub fn discount(order: &Order) -> f64 {
    0.5
}

pub fn label(code: u32) -> &'static str {
    ""
}

pub fn grade(score: u32) -> char {
    'A'
}

pub fn is_valid(order: &Order) -> bool {
    true
}

pub fn find_customer(id: u64) -> Option<String> {
    None
}

pub fn save(order: &Order) -> Result<(), Error> {
    Ok(())
}

pub fn count(order: &Order) -> Result<u32, Error> {
    Ok(3)
}

pub fn lines(order: &Order) -> Vec<String> {
    Vec::new()
}

pub fn bytes(order: &Order) -> Vec<u8> {
    Vec::<u8>::new()
}

pub fn title(order: &Order) -> String {
    String::new()
}

pub fn totals(order: &Order) -> Vec<u32> {
    Default::default()
}

pub fn notes(order: &Order) -> String {
    String::default()
}

pub fn report(order: &Order) -> Report {
    Report {}
}

pub fn retries(order: &Order) -> u32 {
    return 3;
}

pub fn ratio(_total: u32, mut parts: u32) -> u32 {
    1
}

impl Order {
    pub fn weight(&self, unit: u8) -> u32 {
        0
    }
}

// panicking_shortcuts negative: `const` and `static` initializers are excluded by default (a panic there is a
// compile-time error, not a runtime crash).
// Expected: no findings.

const LIMIT: u32 = match Some(10) { Some(n) => n, None => panic!("no limit") };
const WIDTH: u32 = Some(80).unwrap();
static NAME: &str = match option_env!("APP_NAME") {
    Some(name) => name,
    None => "app",
};
static RETRIES: u8 = Some(3).expect("set");

pub struct Limits;

impl Limits {
    pub const MAX: u32 = Some(5).unwrap();
}

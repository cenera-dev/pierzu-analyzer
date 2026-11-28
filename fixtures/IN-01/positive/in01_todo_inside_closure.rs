// IN-01 positive: closures are not units, so a `todo!` inside a closure belongs to the
// enclosing function.
// Expected: 1 Error on line 7 in `handlers::register`.
mod handlers {
    pub fn register(table: &mut Vec<Box<dyn Fn(u32) -> u32>>) {
        table.push(Box::new(|x| x + 1));
        table.push(Box::new(|_| todo!()));
    }
}

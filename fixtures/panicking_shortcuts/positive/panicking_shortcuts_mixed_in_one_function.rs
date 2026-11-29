// panicking_shortcuts positive: every rule once in one function, plus an `unwrap` inside a closure
// (closures are not units; it belongs to `load`).
// Expected in `load`: Warning line 7 (unwrap), Info line 8 (expect), Warning line 10 (unwrap
// in closure), Warning line 12 (panic!).

pub fn load(path: &str) -> Vec<u32> {
    let text = std::fs::read_to_string(path).unwrap();
    let first = text.lines().next().expect("file is not empty");
    let mut values: Vec<u32> = Vec::new();
    text.lines().for_each(|l| values.push(l.parse().unwrap()));
    if values.is_empty() || first.is_empty() {
        panic!("no values in {path}");
    }
    values
}

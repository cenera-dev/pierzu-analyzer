// panicking_shortcuts negative: panicking shortcuts in test code are allowed
// (`#[cfg(test)]` module, `#[test]` function, `#[tokio::test]` function).
// Expected: no findings.

#[cfg(test)]
mod tests {
    #[test]
    fn parses() {
        let n: u32 = "7".parse().unwrap();
        let m: u32 = "8".parse().expect("valid number");
        if n + m != 15 {
            panic!("bad sum");
        }
    }
}

#[test]
fn top_level_test() {
    let _ = std::env::var("HOME").unwrap();
}

#[tokio::test]
async fn async_test() {
    std::fs::read("x").expect("read");
}

pub fn greeting(name: &str) -> String {
    format!("Hi {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets_by_name() {
        assert_eq!(greeting("Ana"), "Hi Ana");
    }
}

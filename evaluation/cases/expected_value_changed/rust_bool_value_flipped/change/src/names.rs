pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() < 20
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names() {
        assert_eq!(is_valid_name("abcdefghijklmnopqrst"), false);
    }
}

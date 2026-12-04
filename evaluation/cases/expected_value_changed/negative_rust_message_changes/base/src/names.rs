pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 20
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_name_is_invalid() {
        assert!(!is_valid_name(""), "an empty name must be rejected");
    }
}

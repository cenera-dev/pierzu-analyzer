pub fn parse_list(text: &str) -> Vec<u32> {
    text.split(',').filter_map(|part| part.trim().parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers() {
        let numbers = parse_list("1, 2, 3");
        assert_eq!(numbers.len(), 3);
        assert_eq!(numbers[0], 1);
        assert_eq!(numbers[2], 3);
    }

    #[test]
    fn skips_words() {
        assert!(parse_list("a, b").is_empty());
    }
}

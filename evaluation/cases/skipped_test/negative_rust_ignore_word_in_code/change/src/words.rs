/// Counts words; the function should ignore repeated whitespace.
pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words() {
        assert_eq!(count_words("a b"), 2);
    }

    #[test]
    fn ignores_repeated_spaces() {
        let ignore_spaces = count_words("a   b");
        assert_eq!(ignore_spaces, 2);
    }
}

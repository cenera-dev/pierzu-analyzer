use list::parse_list;

#[test]
fn parses_numbers() {
    let numbers = parse_list("1, 2, 3");
    assert_eq!(numbers.len(), 3);
    assert_eq!(numbers[0], 1);
}

#[test]
fn skips_words() {
    assert!(parse_list("a, b").is_empty());
}

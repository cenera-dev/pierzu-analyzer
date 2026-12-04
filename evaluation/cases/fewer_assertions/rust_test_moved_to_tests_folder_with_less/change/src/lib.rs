pub fn parse_list(text: &str) -> Vec<u32> {
    text.split(',').filter_map(|part| part.trim().parse().ok()).collect()
}

pub fn make_slug(headline: &str) -> String {
    headline
        .chars()
        .map(|ch| if ch.is_alphanumeric() { ch.to_ascii_lowercase() } else { '_' })
        .collect()
}

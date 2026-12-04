/// `text` with each run of white space, line ends included, as one space, and none at either end: what a report shows on
/// one line.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

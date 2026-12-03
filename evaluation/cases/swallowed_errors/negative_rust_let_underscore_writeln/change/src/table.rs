use std::fmt::Write;

pub fn header() -> String {
    String::from("| name | count |\n")
}

pub fn render(rows: &[(String, usize)]) -> String {
    let mut text = header();
    for (name, count) in rows {
        let _ = writeln!(text, "| {name} | {count} |");
    }
    text
}

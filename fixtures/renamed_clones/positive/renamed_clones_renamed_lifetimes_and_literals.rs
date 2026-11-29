// renamed_clones positive: the bodies differ only in a lifetime ('a vs 'b -> LT), char literals (CHR),
// string literals (STR), float literals (FLT) and names (ID).
// Expected: group of 2 -> one Warning per member (value 2), at lines 5 and 19.

pub fn fields<'a>(line: &'a str, weight: f64) -> (Vec<&'a str>, f64) {
    let mut out: Vec<&'a str> = Vec::new();
    let mut score = 0.25;
    for part in line.split(',') {
        let trimmed = part.trim_matches('"');
        if trimmed.is_empty() || trimmed == "-" {
            continue;
        }
        score += weight * 1.5;
        out.push(trimmed);
    }
    (out, score)
}

pub fn columns<'b>(row: &'b str, factor: f64) -> (Vec<&'b str>, f64) {
    let mut cols: Vec<&'b str> = Vec::new();
    let mut total = 0.75;
    for cell in row.split(';') {
        let clean = cell.trim_matches('\'');
        if clean.is_empty() || clean == "n/a" {
            continue;
        }
        total += factor * 2.5;
        cols.push(clean);
    }
    (cols, total)
}

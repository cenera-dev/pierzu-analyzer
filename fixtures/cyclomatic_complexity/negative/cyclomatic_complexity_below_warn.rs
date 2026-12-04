// cyclomatic_complexity expected: no finding. grade = 9 (one below warn 10).
// Counted: 1 base + 8 marked below.
fn grade(score: u32) -> char {
    if score > 100 || score == 0 { // +1 if, +1 ||
        return '?';
    }
    match score { // +1 match
        90..=100 => 'A',
        80..=89 if score % 2 == 0 => 'B', // +1 guard
        70..=79 => 'C',
        60..=69 => 'D',
        _ => {
            if score > 50 && score % 2 == 0 { // +1 if, +1 &&
                'E'
            } else if score > 40 && score < 45 { // +1 if, +1 &&
                'F'
            } else {
                'G'
            }
        }
    }
}

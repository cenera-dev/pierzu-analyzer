// cyclomatic_complexity expected: no finding. grade = 9 (one below warn 10).
// Counted: 1 base + 8 marked below.
fn grade(score: u32) -> char {
    if score > 100 { // +1 if
        return '?';
    }
    match score {
        90..=100 => 'A', // first arm: +0
        80..=89 => 'B',  // +1
        70..=79 => 'C',  // +1
        60..=69 => 'D',  // +1
        _ => {           // +1
            if score > 50 && score % 2 == 0 { // +1 if, +1 &&
                'E'
            } else if score > 40 { // +1 if
                'F'
            } else {
                'G'
            }
        }
    }
}

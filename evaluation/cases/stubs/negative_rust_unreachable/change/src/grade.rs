pub fn grade(score: u8) -> Option<char> {
    if score > 100 {
        return None;
    }
    let letter = match score {
        90..=100 => 'A',
        75..=89 => 'B',
        50..=74 => 'C',
        0..=49 => 'F',
        _ => unreachable!("scores above 100 were rejected"),
    };
    Some(letter)
}

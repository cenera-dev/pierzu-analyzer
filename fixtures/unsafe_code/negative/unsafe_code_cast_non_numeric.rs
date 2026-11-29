// unsafe_code negative: `as` to `char` or to a type alias is not a cast to a numeric
// primitive. Expected: no finding.
type Meters = f64;

fn letter(b: u8) -> char {
    b as char
}

fn meters(x: f64) -> Meters {
    x as Meters
}

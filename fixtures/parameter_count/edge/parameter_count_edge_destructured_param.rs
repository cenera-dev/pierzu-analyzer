// parameter_count edge: a destructured tuple / struct / array parameter counts as 1.
// 3 destructured + 2 plain = 5 (7 bindings would be wrong).
// Expected: Warning, value 5.
struct Point {
    x: u8,
    y: u8,
}

fn destructured((a, b): (u8, u8), Point { x, y }: Point, [p, q]: [u8; 2], c: u8, d: u8) -> u8 {
    a + b + x + y + p + q + c + d
}

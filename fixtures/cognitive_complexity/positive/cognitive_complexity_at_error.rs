// cognitive_complexity expected: scan = 25 -> Error (boundary: exactly at error 25).
// let-else is structural (+1 + nesting); its `else` block is not an extra flat +1.
// Match arm bodies and closure bodies are nested one level deeper. (nN) = nesting level.
fn scan(grid: &[Vec<i32>], target: i32) -> Option<(usize, usize)> {
    let Some(first) = grid.first() else { // +1 let-else (n0)
        return None;
    };
    for (r, row) in grid.iter().enumerate() { // +1 for (n0)
        for (c, v) in row.iter().enumerate() { // +2 for (n1)
            if *v == target { // +3 if (n2)
                return Some((r, c));
            } else if *v > target && first.len() > c { // +1 else if, +1 &&
                continue;
            }
            match v.checked_sub(target) { // +3 match (n2)
                Some(d) => {
                    while d > 0 { // +4 while (n3, inside an arm body)
                        break;
                    }
                }
                None => {}
            }
        }
    }
    let mut i = 0;
    loop { // +1 loop (n0)
        i += 1;
        if i > 10 || target < 0 || first.is_empty() { // +2 if (n1), +1 ||
            break;
        }
    }
    let ok = grid.iter().all(|row| {
        row.iter().any(|v| if *v > 0 { true } else { false }) // +3 if (n2: two closures), +1 else
    });
    if !ok { return None; } // +1 if (n0)
    None
}

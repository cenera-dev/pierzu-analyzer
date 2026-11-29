// cognitive_complexity expected: no finding. settle = 14 (one below warn 15). (nN) = nesting level.
fn settle(orders: &[(u32, bool)], cap: u32) -> u32 {
    let mut filled = 0;
    for (qty, urgent) in orders { // +1 for (n0)
        if *urgent { // +2 if (n1)
            match qty { // +3 match (n2)
                0 => continue, // unlabeled continue: +0
                q => filled += q,
            }
        } else if filled + qty <= cap { // +1 else if
            filled += qty;
        }
        while filled > cap { // +2 while (n1)
            filled -= 1;
        }
    }
    if filled == 0 || cap == 0 { // +1 if (n0), +1 ||
        return 0;
    }
    filled.checked_mul(2).map(|v| if v > cap { cap } else { v }).unwrap_or(cap) // +2 if (n1, in closure), +1 else
}

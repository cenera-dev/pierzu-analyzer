// cognitive_complexity expected: tokenize = 27 -> Error (above error 25).
// Deep nesting dominates: the innermost `if` alone adds +5. (nN) = nesting level.
fn tokenize(src: &str, strict: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in src.chars() { // +1 for (n0)
        if ch.is_whitespace() { // +2 if (n1)
            if !cur.is_empty() { // +3 if (n2)
                out.push(cur.clone());
                cur.clear();
            }
        } else if ch == '#' && strict { // +1 else if, +1 &&
            break;
        } else { // +1 else
            cur.push(ch);
        }
        match ch { // +2 match (n1)
            '(' | ')' => {
                if strict || cur.len() > 1 { // +3 if (n2), +1 ||
                    for c in cur.drain(..) { // +4 for (n3)
                        if c == '(' { // +5 if (n4)
                            out.push(c.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !cur.is_empty() && strict || out.is_empty() { // +1 if (n0), +2 (&& then ||)
        out.push(cur);
    }
    out
}

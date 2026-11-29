// cognitive_complexity expected: no finding. load = 14 (below warn 15).
// +0: unlabeled break/continue, return, `?`, and control flow inside macro token trees.
fn load(lines: &[&str]) -> Result<Vec<i64>, std::num::ParseIntError> {
    let mut out = Vec::new();
    for line in lines { // +1 for (n0)
        if line.is_empty() { // +2 if (n1)
            continue;
        }
        let n: i64 = line.trim().parse()?;
        assert!(n > 0 && n < 100 || n == -1, "{}", if n > 0 { "a" } else { "b" });
        while out.len() > 10 { // +2 while (n1)
            if out.len() > 20 { // +3 if (n2)
                return Ok(out);
            }
            break;
        }
        out.push(n);
    }
    loop { // +1 loop (n0)
        if out.is_empty() && lines.is_empty() { // +2 if (n1), +1 &&
            break;
        }
        out.pop();
    }
    println!("{}", match out.len() { 0 => "none", _ => "some" });
    if out.len() > 3 { // +1 if (n0)
        out.truncate(3);
    } else { // +1 else
        out.push(0);
    }
    Ok(out)
}

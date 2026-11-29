// cognitive_complexity expected: Tree::depth = 20 -> Warning (above warn 15, below error 25).
// Labeled jumps +1, recursion via Self::depth +1 (once). (nN) = nesting level.
struct Tree { kids: Vec<Tree>, val: i32 }

impl Tree {
    fn depth(&self, max: i32) -> i32 {
        if self.kids.is_empty() && self.val > 0 { // +1 if (n0), +1 &&
            return 1;
        }
        let mut best = 0;
        'outer: for k in &self.kids { // +1 for (n0)
            for j in &k.kids { // +2 for (n1)
                if j.val < 0 || j.val > max { // +3 if (n2), +1 ||
                    continue 'outer; // +1 labeled continue
                }
                if j.val == max { // +3 if (n2)
                    break 'outer; // +1 labeled break
                }
            }
            let d = Self::depth(k, max - 1); // +1 recursion
            if d > best { // +2 if (n1)
                best = d;
            } else { // +1 else
                best += 0;
            }
        }
        while best > max && max > 0 { // +1 while (n0), +1 &&
            best -= 1;
        }
        best + 1
    }
}

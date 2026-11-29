// cyclomatic_complexity expected: <Token as Display>::fmt = 20 -> Error (boundary: exactly at error 20).
// Counted: 1 base + 19. `?` and write! (a macro) add nothing; the closure's && counts.
use std::fmt::{Display, Formatter, Result};

enum Token { Num(i64), Op(char), Name(String), End }

impl Display for Token {
    fn fmt(&self, f: &mut Formatter) -> Result {
        let s = match self {
            Token::Num(n) if *n < 0 => "neg",         // first arm +0, guard +1
            Token::Num(0) => "zero",                   // +1
            Token::Num(_) => "num",                    // +1
            Token::Op('+' | '-') => "additive",        // +1 (or-pattern adds nothing)
            Token::Op(_) => "op",                      // +1
            Token::Name(n) if n.is_empty() => "empty", // +1 arm, +1 guard
            Token::Name(_) => "name",                  // +1
            Token::End => "end",                       // +1
        };
        let Some(first) = s.chars().next() else { return Ok(()) }; // +1 let-else
        if first == 'n' && s.len() > 3 || s == "op" { // +1 if, +1 &&, +1 ||
            write!(f, "[")?;
        } else if first == 'e' { // +1 if
            write!(f, "(")?;
        }
        for c in s.chars() { // +1 for
            while c == 'x' { // +1 while
                break;
            }
            if c.is_uppercase() || c.is_numeric() { // +1 if, +1 ||
                continue;
            }
        }
        let ok = |c: char| c.is_alphabetic() && c != 'q'; // +1 && (closure content counts)
        write!(f, "{}", ok(first))
    }
}

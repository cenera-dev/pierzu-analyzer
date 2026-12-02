// cyclomatic_complexity expected: <Token as Display>::fmt = 20 -> Error (boundary: exactly at error 20).
// Counted: 1 base + 19. `?` and write! (a macro) add nothing; the closure's && is not in a condition.
use std::fmt::{Display, Formatter, Result};

enum Token { Num(i64), Op(char), Name(String), End }

impl Display for Token {
    fn fmt(&self, f: &mut Formatter) -> Result {
        let s = match self { // +1 match
            Token::Num(n) if *n < 0 && *n > -10 => "small-neg", // +1 guard, +1 &&
            Token::Num(n) if *n < 0 => "neg",                   // +1 guard
            Token::Num(0) => "zero",
            Token::Num(_) => "num",
            Token::Op('+' | '-') => "additive",
            Token::Op(_) => "op",
            Token::Name(n) if n.is_empty() || n == "_" => "empty", // +1 guard, +1 ||
            Token::Name(_) => "name",
            Token::End => "end",
        };
        let Some(first) = s.chars().next() else { return Ok(()) }; // +1 let-else
        if first == 'n' && s.len() > 3 || s == "op" { // +1 if, +1 &&, +1 ||
            write!(f, "[")?;
        } else if first == 'e' { // +1 if
            write!(f, "(")?;
        }
        for c in s.chars() { // +1 for
            while c == 'x' && f.alternate() || c == 'y' { // +1 while, +1 &&, +1 ||
                break;
            }
            if c.is_uppercase() || c.is_numeric() { // +1 if, +1 ||
                continue;
            }
        }
        let ok = |c: char| c.is_alphabetic() && c != 'q'; // +0: not in a condition
        if ok(first) && s != "end" { // +1 if, +1 &&
            write!(f, "{}", first)
        } else {
            write!(f, "{}", s)
        }
    }
}

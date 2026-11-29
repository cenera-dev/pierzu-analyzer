// cyclomatic_complexity expected: Parser::next_token = 14 -> Warning (above warn 10, below error 20).
// Counted: 1 base + 13 (match guards count, as do && / || inside them).
struct Parser {
    pos: usize,
    text: Vec<char>,
}

impl Parser {
    fn next_token(&mut self) -> Option<char> {
        while self.pos < self.text.len() {
            // +1 while
            let c = self.text[self.pos];
            self.pos += 1;
            match c {
                ' ' | '\t' => continue,                                  // first arm: +0
                '#' if self.pos == 1 => return None,                     // +1 arm, +1 guard
                'a'..='z' => return Some(c),                             // +1 arm
                '0'..='9' if c != '0' || self.pos > 2 => return Some(c), // +1 arm, +1 guard, +1 ||
                _ => {}                                                  // +1 arm
            }
            if c == '\n' && self.pos > 1 && self.pos < 80 {
                // +1 if, +2 &&
                return Some('\n');
            }
            for _ in 0..2 {
                // +1 for
                if self.pos % 2 == 0 {
                    // +1 if
                    self.pos += 1;
                }
            }
        }
        None
    }
}

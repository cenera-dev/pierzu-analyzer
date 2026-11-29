// nesting_depth expected: Decoder::run = 5 -> Warning (above warn 4, below error 6).
// match arm bodies, closures and unsafe blocks each add a level.
// Finding line = the line of the deepest construct (the `unsafe` block).
struct Decoder { buf: Vec<u8> }

impl Decoder {
    fn run(&mut self) -> usize {
        let mut n = 0;
        for b in &self.buf { // body depth 1
            match b { // arm bodies depth 2
                0 => {}
                _ => {
                    if *b > 10 { // body depth 3
                        let f = |x: u8| { // closure body depth 4
                            unsafe { x.unchecked_add(1) } // body depth 5 <- deepest
                        };
                        n += f(*b) as usize;
                    }
                }
            }
        }
        n
    }
}

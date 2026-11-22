fn classify(n: i32) -> &'static str {
    if n < 0 {
        "negative"
    } else if n == 0 {
        "zero"
    } else {
        "positive"
    }
}

struct Counter {
    count: usize,
}

impl Counter {
    fn add(&mut self, step: usize) -> usize {
        // the receiver `&mut self` is not a parameter
        self.count += step;
        self.count
    }
}

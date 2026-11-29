// stubs positive: each of the four marker words once, in line and block comments inside a function.
// Expected in `Cache::evict`: 4 Info findings, lines 9, 11, 12 and 14.
pub struct Cache {
    items: Vec<u64>,
}

impl Cache {
    pub fn evict(&mut self) {
        // TODO: use an LRU policy instead of dropping the oldest item
        if !self.items.is_empty() {
            self.items.remove(0); // FIXME: O(n) on every eviction
            /* XXX this assumes items are sorted by age */
        }
        // HACK: shrink so the benchmark stays under its memory budget
        self.items.shrink_to_fit();
    }
}

// Free functions, nested functions and closures.

pub fn run(items: &[i32]) -> i32 {
    // A closure is part of `run`, not a unit.
    let double = |x: &i32| x * 2;

    fn helper(x: i32) -> i32 {
        fn deeper() {}
        deeper();
        x + 1
    }

    items.iter().map(double).map(helper).sum()
}

async fn fetch() {}

const fn answer() -> u32 {
    42
}

/// Doc comments don't count, attributes do: this unit starts at `#[inline]`.
#[inline]
#[must_use]
fn attributed() -> u32 {
    1
}

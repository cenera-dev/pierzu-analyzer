pub fn ratio(part: u32, whole: u32) -> u32 {
    if whole == 0 {
        panic!("whole must not be 0");
    }
    part * 100 / whole
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "whole must not be 0")]
    fn rejects_zero_whole() {
        ratio(1, 0);
    }
}

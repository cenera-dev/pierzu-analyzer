pub fn ratio(part: u32, whole: u32) -> u32 {
    if whole == 0 {
        panic!("whole must not be 0");
    }
    part * 100 / whole
}

// unsafe_code negative: escapes inside test code are not reported. Expected: no finding.
#[cfg(test)]
mod tests {
    #[test]
    fn casts_and_unsafe() {
        let x = 300_i64 as u8;
        let y = unsafe { std::mem::transmute::<u32, f32>(1) };
        assert!(x > 0 && y > 0.0);
    }
}

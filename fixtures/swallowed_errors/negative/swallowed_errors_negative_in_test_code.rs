// swallowed_errors negative: swallowed errors inside test code are excluded
// (`#[cfg(test)]` module, `#[test]` function, `#[tokio::test]` function).
// Expected: no findings.

#[cfg(test)]
mod tests {
    #[test]
    fn cleanup_is_best_effort() {
        let _ = std::fs::remove_file("tmp.txt");
        std::fs::remove_dir("tmp").ok();
    }
}

#[test]
fn top_level_test() {
    if let Err(_) = std::fs::remove_file("other.txt") {}
}

#[tokio::test]
async fn async_test() {
    match std::fs::remove_file("async.txt") {
        Ok(()) => (),
        Err(_) => {}
    }
}

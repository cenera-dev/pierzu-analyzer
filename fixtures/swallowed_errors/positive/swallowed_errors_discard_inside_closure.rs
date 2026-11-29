// swallowed_errors positive: closures are not units, so a discard inside a closure belongs to the
// enclosing function.
// Expected: 1 Warning on line 7 in `remove_all`.

pub fn remove_all(paths: &[String]) {
    paths.iter().for_each(|p| {
        let _ = std::fs::remove_file(p);
    });
}

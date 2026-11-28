// IN-01 negative: test code is excluded, both for the macros ("in non-test code") and for
// marker comments (shared rule §1.4: test code is excluded unless the metric says otherwise).
// Expected: no findings.

#[cfg(test)]
mod tests {
    // TODO: cover the error path
    #[test]
    fn exports() {
        todo!()
    }
}

#[test]
fn imports() {
    // FIXME: flaky on Windows
    unimplemented!()
}

// lint_suppressions negative: macros are opaque; attributes inside token trees are not seen.
// Expected: no finding.
macro_rules! quiet {
    ($name:ident) => {
        #[allow(dead_code)]
        fn $name() {}
    };
}

quiet!(hidden);

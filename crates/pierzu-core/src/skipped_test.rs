//! Tests that don't run, as each language finds them.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedTest {
    /// 1-based line of the attribute, test macro, skip call or comment.
    pub line: usize,
    /// What tells the test apart from others in the file: its name, the skip call or the comment's text.
    pub key: String,
    /// Why it is skipped, when the code says (`#[ignore = "needs network"]`).
    pub reason: Option<String>,
    pub how: Skip,
}

impl SkippedTest {
    /// Found at the start of `node`, with no reason given.
    pub fn at(node: tree_sitter::Node, key: &str, how: Skip) -> Self {
        Self {
            line: node.start_position().row + 1,
            key: key.to_owned(),
            reason: None,
            how,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// Marked so the test runner leaves it out (`#[ignore]`, a `DISABLED_` name, a hidden tag).
    Ignored,
    /// The test stops itself when it runs (`GTEST_SKIP()`).
    SkippedWhenRun,
    /// A test written in a comment.
    CommentedOut,
}

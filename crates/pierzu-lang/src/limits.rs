//! The safety limits: a file over one is not analyzed, so that one unusual file cannot stop, crash or stall a run.

use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::{Duration, Instant};
use tree_sitter::{Node, ParseState};

const MEGABYTE: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub largest_file_bytes: u64,
    /// In levels of the syntax tree, which Pierzu's walks follow: an `if` in a block is two levels, an `else if` too.
    pub deepest_nesting: usize,
    /// For all the parses of one file together.
    pub longest_parse: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            largest_file_bytes: 10 * MEGABYTE,
            deepest_nesting: 1000,
            longest_parse: Duration::from_secs(10),
        }
    }
}

/// The limit that a file is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Size(u64),
    Nesting(usize),
    ParseTime(Duration),
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size(bytes) if bytes % MEGABYTE == 0 => {
                write!(f, "larger than {} MB", bytes / MEGABYTE)
            }
            Self::Size(bytes) => write!(f, "larger than {} bytes", with_commas(*bytes)),
            Self::Nesting(levels) => {
                write!(f, "nested more than {} levels deep", with_commas(levels))
            }
            Self::ParseTime(time) => {
                write!(f, "takes more than {} s to parse", time.as_secs_f64())
            }
        }
    }
}

fn with_commas(number: impl fmt::Display) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// The bytes of `path`, or `None` when it has more than `largest` bytes. Never reads more than one byte past the limit,
/// so a file that grows while it is read cannot slip through.
pub(crate) fn read_within(path: &Path, largest: u64) -> io::Result<Option<Vec<u8>>> {
    if std::fs::metadata(path)?.len() > largest {
        return Ok(None);
    }
    let bytes = read_start(path, largest.saturating_add(1))?;
    let within = u64::try_from(bytes.len()).is_ok_and(|length| length <= largest);
    Ok(within.then_some(bytes))
}

/// At most the first `length` bytes of `path`.
pub(crate) fn read_start(path: &Path, length: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(length).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The lines of `path` with a character that is not white space, read a piece at a time: the file can be too large to
/// hold.
pub(crate) fn count_non_blank_lines(path: &Path) -> io::Result<usize> {
    non_blank_lines_in(BufReader::new(File::open(path)?))
}

/// [`count_non_blank_lines`] of a text already read.
pub(crate) fn non_blank_lines(text: &str) -> usize {
    non_blank_lines_in(text.as_bytes()).unwrap_or_default()
}

/// A line counts once however long it is. Only ASCII white space is blank, the same in a file read from disk and in its
/// decoded text. A zero byte counts as white space, so that the blank lines of a UTF-16 file read from disk are blank.
fn non_blank_lines_in(mut reader: impl BufRead) -> io::Result<usize> {
    let (mut count, mut has_code) = (0, false);
    loop {
        let piece = reader.fill_buf()?;
        if piece.is_empty() {
            return Ok(count + usize::from(has_code));
        }
        for &byte in piece {
            if byte == b'\n' {
                count += usize::from(has_code);
                has_code = false;
            } else if byte != 0 && !byte.is_ascii_whitespace() {
                has_code = true;
            }
        }
        let length = piece.len();
        reader.consume(length);
    }
}

/// The number of levels below `root`, counted without recursion.
pub(crate) fn depth(root: Node) -> usize {
    let mut cursor = root.walk();
    let (mut depth, mut deepest) = (0, 0);
    loop {
        if cursor.goto_first_child() {
            depth += 1;
            deepest = deepest.max(depth);
            continue;
        }
        while !cursor.goto_next_sibling() {
            if depth == 0 || !cursor.goto_parent() {
                return deepest;
            }
            depth -= 1;
        }
    }
}

/// When the parsing of a file must stop; never when that is too far to be told as a time.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Deadline(Option<Instant>);

impl Deadline {
    pub(crate) fn after(time: Duration) -> Self {
        Self(Instant::now().checked_add(time))
    }

    pub(crate) fn has_passed(self) -> bool {
        self.0.is_some_and(|deadline| Instant::now() > deadline)
    }

    /// Tells tree-sitter to stop once the deadline has passed.
    pub(crate) fn stop(self) -> impl FnMut(&ParseState) -> ControlFlow<()> {
        move |_| match self.has_passed() {
            true => ControlFlow::Break(()),
            false => ControlFlow::Continue(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_told_in_plain_numbers() {
        let limits = Limits::default();
        assert_eq!(
            Limit::Size(limits.largest_file_bytes).to_string(),
            "larger than 10 MB"
        );
        assert_eq!(
            Limit::Nesting(limits.deepest_nesting).to_string(),
            "nested more than 1,000 levels deep"
        );
        assert_eq!(
            Limit::ParseTime(limits.longest_parse).to_string(),
            "takes more than 10 s to parse"
        );
        assert_eq!(Limit::Size(1500).to_string(), "larger than 1,500 bytes");
        assert_eq!(
            Limit::ParseTime(Duration::from_millis(500)).to_string(),
            "takes more than 0.5 s to parse"
        );
    }

    #[test]
    fn lines_with_code_are_counted_without_holding_the_file() {
        let path = std::env::temp_dir().join(format!("pierzu-lines-{}.rs", std::process::id()));
        let count = |bytes: &[u8]| {
            std::fs::write(&path, bytes).unwrap();
            count_non_blank_lines(&path).unwrap()
        };
        let utf16: Vec<u8> = "\u{feff}a\r\n\r\n b\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let text = "a\n\n  \t\r\nb\r\n  c\n\0";
        let counts = [count(text.as_bytes()), count(&utf16)];
        std::fs::remove_file(&path).unwrap();
        assert_eq!(counts, [3, 2]);
        assert_eq!(non_blank_lines(text), counts[0]);
    }

    #[test]
    fn commas_split_thousands() {
        let cases = [
            (0, "0"),
            (999, "999"),
            (1000, "1,000"),
            (1_234_567, "1,234,567"),
        ];
        for (number, text) in cases {
            assert_eq!(with_commas(number), text);
        }
    }
}

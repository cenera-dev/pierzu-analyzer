use crate::blanked_forms::parse_around_unreadable_forms;
use crate::ignored_text::parse_ignoring;
use crate::{
    IgnoredMacros, Language, PathPatterns, ProjectMacros, language_for_path, project_root,
};
use pierzu_core::ParsedFile;
use std::path::{Path, PathBuf};
use tree_sitter::Parser;

/// Errors carry their cause in the message (`"<path>: cannot read file: <io error>"`), so printing one error is
/// enough. The cause is not also exposed as `source()`, which would make error-chain printers show it twice.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("{}: no supported language for this file", path.display())]
    Unsupported { path: PathBuf },
    #[error("{}: cannot read file: {cause}", path.display())]
    Read {
        path: PathBuf,
        cause: std::io::Error,
    },
    #[error("the {language} grammar does not match the tree-sitter version: {cause}")]
    Grammar {
        language: &'static str,
        cause: tree_sitter::LanguageError,
    },
    #[error("{}: the parser returned no tree", path.display())]
    NoTree { path: PathBuf },
}

/// What the project's configuration changes in how its files are read.
#[derive(Debug, Clone, Default)]
pub struct ParseSettings {
    pub ignored_macros: IgnoredMacros,
}

impl ParseSettings {
    /// Reads the export macros of the project of `root` that its files under `root` use like the names in
    /// `ignored_macros`: see [`ProjectMacros`].
    pub fn for_project(&self, root: &Path, ignored: &PathPatterns) -> Self {
        self.with_export_macros_of(&ProjectMacros::read(root, ignored), &[])
    }

    /// Reads the export macros that `macros` defines, and that it or one of `also_used_in` uses, like the names in
    /// `ignored_macros`.
    pub fn with_export_macros_of(
        &self,
        macros: &ProjectMacros,
        also_used_in: &[&ProjectMacros],
    ) -> Self {
        let found = macros.export_macros(also_used_in, &self.ignored_macros);
        Self {
            ignored_macros: self.ignored_macros.with_found(found),
        }
    }
}

/// Reads and parses `path` with the language its extension selects; unit names come from the language's
/// [`Language::name_path`], so they don't depend on how `path` was written. Uses the default settings.
pub fn parse_file(path: &Path) -> Result<ParsedFile, ParseError> {
    let language = language_for_path(path).ok_or_else(|| ParseError::Unsupported {
        path: path.to_path_buf(),
    })?;
    let file = parse_source(language, path.to_path_buf(), read_source(path)?)?;
    Ok(file.with_name_path(language.name_path(path, &project_root(path))))
}

/// Reads `path` as text whatever its encoding: byte-order marks are honoured and invalid UTF-8 is read as
/// Latin-1.
pub fn read_source(path: &Path) -> Result<String, ParseError> {
    let bytes = std::fs::read(path).map_err(|cause| ParseError::Read {
        path: path.to_path_buf(),
        cause,
    })?;
    Ok(decode(bytes))
}

/// [`parse_source_with`] the default settings, not the project's.
pub fn parse_source(
    language: &dyn Language,
    path: PathBuf,
    source: String,
) -> Result<ParsedFile, ParseError> {
    parse_source_with(language, path, source, &ParseSettings::default())
}

/// Parses `source` as `language`. Code the parser cannot read still gives a tree: see
/// [`ParsedFile::has_parse_errors`]. Nothing is read from disk, so unit names are built from the file name only
/// unless the caller sets [`ParsedFile::with_name_path`].
pub fn parse_source_with(
    language: &dyn Language,
    path: PathBuf,
    source: String,
    settings: &ParseSettings,
) -> Result<ParsedFile, ParseError> {
    let ignored = language.ignored_text(&source, settings);
    let mut parser = Parser::new();
    parser
        .set_language(&language.grammar())
        .map_err(|cause| ParseError::Grammar {
            language: language.name(),
            cause,
        })?;
    let mut parse = |source: String| {
        let Some(tree) = parser.parse(&source, None) else {
            return Err(ParseError::NoTree { path: path.clone() });
        };
        let file = ParsedFile::new(path.clone(), language.name(), source, tree);
        let accepted = language.accepted_errors(&file);
        Ok(file.with_accepted_errors(accepted))
    };
    let file = if ignored.is_empty() {
        parse(source)?
    } else {
        parse_ignoring(language, &source, ignored, &mut parse)?
    };
    let file = parse_around_unreadable_forms(language, file, parse)?;
    let swallowed = language.swallowed_lines(&file);
    Ok(file.with_swallowed_lines(swallowed))
}

/// Turns a file's bytes into text, so every file is analyzed instead of skipped:
/// - a UTF-16 byte-order mark (common in Visual Studio files) selects UTF-16 LE or BE;
/// - a UTF-8 byte-order mark is dropped;
/// - bytes that are not valid UTF-8 (often Latin-1 or Windows-1252 in older C++) are read as Latin-1, one
///   character per byte, so every line keeps its characters.
fn decode(mut bytes: Vec<u8>) -> String {
    match bytes.as_slice() {
        [0xFF, 0xFE, rest @ ..] => decode_utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => decode_utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, ..] => {
            bytes.drain(..3);
            decode_utf8_or_latin1(bytes)
        }
        _ => decode_utf8_or_latin1(bytes),
    }
}

/// A trailing odd byte cannot form a code unit and is dropped; unpaired surrogates become U+FFFD.
fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let (pairs, _odd_byte) = bytes.as_chunks::<2>();
    char::decode_utf16(pairs.iter().copied().map(unit))
        .map(|decoded| decoded.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn decode_utf8_or_latin1(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| error.as_bytes().iter().copied().map(char::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust};

    fn parse(language: &dyn Language, source: &str) -> ParsedFile {
        parse_source(language, PathBuf::from("sample"), source.to_string()).unwrap()
    }

    #[test]
    fn valid_code_has_no_parse_errors() {
        let samples: [(&dyn Language, &str); 2] =
            [(&Rust, "fn main() {}"), (&Cpp, "int main() { return 0; }")];
        for (language, source) in samples {
            let file = parse(language, source);
            assert_eq!(file.language(), language.name());
            assert!(!file.has_parse_errors(), "{source}");
        }
    }

    #[test]
    fn broken_code_still_gives_a_tree_with_errors() {
        let samples: [(&dyn Language, &str, &str); 2] = [
            (&Rust, "fn main( {", "source_file"),
            (&Cpp, "int main( {", "translation_unit"),
        ];
        for (language, source, root) in samples {
            let file = parse(language, source);
            assert!(file.has_parse_errors(), "{source}");
            assert_eq!(file.tree().root_node().kind(), root, "{source}");
        }
    }

    #[test]
    fn parses_a_file_from_disk() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        let file = parse_file(&path).unwrap();
        assert_eq!(file.path(), path);
        assert_eq!(file.language(), "rust");
        assert!(file.source().contains("pub use"));
        assert!(!file.has_parse_errors());
    }

    #[test]
    fn unsupported_files_are_rejected_before_reading() {
        let error = parse_file(Path::new("does-not-exist.txt")).unwrap_err();
        assert!(matches!(error, ParseError::Unsupported { .. }));
    }

    #[test]
    fn missing_files_are_a_read_error_naming_file_and_cause() {
        let error = parse_file(Path::new("does-not-exist.rs")).unwrap_err();
        assert!(matches!(error, ParseError::Read { .. }));
        let message = error.to_string();
        let cause = message.strip_prefix("does-not-exist.rs: cannot read file: ");
        assert!(cause.is_some_and(|cause| !cause.is_empty()), "{message}");
    }

    #[test]
    fn utf8_is_kept_and_its_byte_order_mark_dropped() {
        assert_eq!(decode("caf\u{e9}".as_bytes().to_vec()), "caf\u{e9}");
        assert_eq!(decode(b"\xEF\xBB\xBFint x;".to_vec()), "int x;");
    }

    #[test]
    fn invalid_utf8_is_read_as_latin1() {
        assert_eq!(
            decode(b"// caf\xe9\nint x;\n".to_vec()),
            "// caf\u{e9}\nint x;\n"
        );
    }

    #[test]
    fn utf16_is_decoded_by_its_byte_order_mark() {
        let text = "int caf\u{e9};\n";
        let with_bom = |bom: [u8; 2], unit_bytes: fn(u16) -> [u8; 2]| -> Vec<u8> {
            bom.into_iter()
                .chain(text.encode_utf16().flat_map(unit_bytes))
                .collect()
        };
        assert_eq!(decode(with_bom([0xFF, 0xFE], u16::to_le_bytes)), text);
        assert_eq!(decode(with_bom([0xFE, 0xFF], u16::to_be_bytes)), text);
    }
}

//! Language support: parsing with tree-sitter and extracting units (Rust, C++).

mod cpp;
mod discover;
mod language;
mod parse;
mod paths;
mod rust;
mod walk;

pub use cpp::Cpp;
pub use discover::{Discovery, SourceFile, discover, is_generated};
pub use language::{LANGUAGES, Language, language_for_path};
pub use parse::{ParseError, parse_file, parse_source, read_source};
pub use paths::project_root;
pub use rust::Rust;

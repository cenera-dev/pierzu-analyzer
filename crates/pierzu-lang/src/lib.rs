//! Language support: parsing with tree-sitter and extracting units (Rust, C++).

mod cpp;
mod language;
mod parse;
mod rust;

pub use cpp::Cpp;
pub use language::{LANGUAGES, Language, language_for_path};
pub use parse::{ParseError, parse_file, parse_source};
pub use rust::Rust;

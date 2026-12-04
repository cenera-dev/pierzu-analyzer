//! Language support: parsing with tree-sitter and extracting units (Rust, C++).

mod blanked_forms;
mod cpp;
mod discover;
mod export_macros;
mod ignore_comments;
mod ignored_names;
mod ignored_text;
mod language;
mod languages;
mod limits;
mod lines_of_code;
mod load;
mod parse;
mod path_patterns;
mod paths;
mod pattern;
mod rust;
mod safety_comments;
mod syntax;
mod test_assertions;
mod tokens;
mod walk;

pub use cpp::{Cpp, IgnoredMacros};
pub use discover::{DiscoverError, Discovery, SourceFile, discover, discover_ignoring};
pub use export_macros::ProjectMacros;
pub use ignored_names::{IgnoredNames, check_macro_name};
pub use language::Language;
pub use languages::{
    LANGUAGES, language_for_path, language_named, pattern_query, production_lines_of_code,
};
pub use limits::{Limit, Limits};
pub use lines_of_code::CodeLines;
pub use load::{Loaded, OverLimit, ReadFiles, load, load_project, read_files};
pub use parse::{
    ParseError, ParseSettings, parse_file, parse_source, parse_source_with, read_source,
};
pub use path_patterns::PathPatterns;
pub use paths::project_root;
pub use pattern::{Pattern, PatternMatch, PatternQuery};
pub use rust::Rust;
pub use syntax::{
    BooleanOperator, ConstDeclaration, Construct, ConstructKind, Placeholder, Syntax, TokenRole,
};
pub use test_assertions::TestWithoutAssertion;
pub use tokens::{Stream, Token, file_tokens, renamable_name_starts, tokens};
pub use walk::next_outside_subtree;

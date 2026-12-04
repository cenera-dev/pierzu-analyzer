//! Reads another commit of a trusted repository. The only crate that runs Git; it changes no file, index or hook of it.

mod base_files;
mod command;
mod export_path;
mod git_lfs;
mod reference;
mod repository;
mod temporary_folder;

pub use command::GitError;
pub use git_lfs::is_lfs_pointer;
pub use repository::{Commit, Export, Index, IndexFile, NotFiles, Repository};
pub use temporary_folder::TemporaryFolder;

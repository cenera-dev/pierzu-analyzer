//! Files of the base that a change no longer analyzes, while their code is still in the project.

use pierzu_core::{AnalyzedFile, RepoPath};
use pierzu_git::Index;
use pierzu_report::NeedsHuman;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Files of the base that are not analyzed now, but are still in the index (ignored, generated, a link, another
/// repository, a folder that is left out), or whose content is in a file that is not analyzed: in the index, new since
/// the base, under any name; or, not yet in the index, in the same folder with the same stem or the whole name and more.
pub fn no_longer_analyzed(
    [export, root]: [&Path; 2],
    [base, change]: [&[AnalyzedFile]; 2],
    (base_ids, index): (&HashMap<String, String>, &Index),
    is_reported: impl Fn(&RepoPath) -> bool,
) -> Vec<NeedsHuman> {
    let analyzed = lowercase(change.iter().map(|file| file.path().as_str()));
    let gone: Vec<&RepoPath> = base
        .iter()
        .map(AnalyzedFile::path)
        .filter(|path| is_reported(path) && !analyzed.contains(&path.as_str().to_lowercase()))
        .collect();
    if gone.is_empty() {
        return Vec::new();
    }
    let places = Places::new([export, root], analyzed, base_ids, index);
    gone.into_iter().filter_map(|path| {
        let path = path.as_str();
        let what = if places.is_still_there(path) {
            "is there, but it is not analyzed any more (ignored, generated, a link or another repository)".to_owned()
        } else {
            format!("is not analyzed any more: it is {} now", places.moved_to(path)?)
        };
        Some(NeedsHuman {
            kind: "no_longer_analyzed",
            file: path.to_owned(),
            line: 0,
            message: what,
        })
    })
    .collect()
}

/// Where the files of the base can be now. Paths are compared without case.
struct Places<'a> {
    export: &'a Path,
    root: &'a Path,
    base_ids: &'a HashMap<String, String>,
    analyzed: HashSet<String>,
    tracked: HashSet<String>,
    /// With `/` at the end.
    submodules: Vec<String>,
    /// Files of the index that are not analyzed and are new or changed since the base.
    new_by_id: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Places<'a> {
    fn new(
        [export, root]: [&'a Path; 2],
        analyzed: HashSet<String>,
        base_ids: &'a HashMap<String, String>,
        index: &'a Index,
    ) -> Self {
        let index_files = index.files.iter().map(|file| file.path.as_str());
        let links = index.not_files.links.iter().map(String::as_str);
        let submodules = index.not_files.submodules.iter();
        let mut places = Places {
            export,
            root,
            base_ids,
            analyzed,
            tracked: lowercase(index_files.chain(links)),
            submodules: submodules
                .map(|path| format!("{}/", path.to_lowercase()))
                .collect(),
            new_by_id: HashMap::new(),
        };
        for file in &index.files {
            if base_ids.get(&file.path) != Some(&file.id) && !places.is_analyzed(&file.path) {
                places
                    .new_by_id
                    .entry(&file.id)
                    .or_default()
                    .push(&file.path);
            }
        }
        places
    }

    fn is_analyzed(&self, path: &str) -> bool {
        self.analyzed.contains(&path.to_lowercase())
    }

    fn is_tracked(&self, path: &str) -> bool {
        self.tracked.contains(&path.to_lowercase())
    }

    /// In the index and on the disk, or in a folder that is another repository now.
    fn is_still_there(&self, path: &str) -> bool {
        let lowercase = path.to_lowercase();
        let in_submodule = self
            .submodules
            .iter()
            .any(|folder| lowercase.starts_with(folder.as_str()));
        in_submodule || (self.tracked.contains(&lowercase) && self.root.join(path).exists())
    }

    /// A file that is not analyzed and has its content: in the index under any name, or beside it and not yet in the index.
    fn moved_to(&self, path: &str) -> Option<String> {
        let id = self.base_ids.get(path);
        let in_index = id.and_then(|id| self.new_by_id.get(id.as_str()));
        let mut on_disk = in_index
            .into_iter()
            .flatten()
            .filter(|other| self.root.join(other).exists());
        if let Some(found) = on_disk.next() {
            return Some((*found).to_owned());
        }
        let itself = path.to_lowercase();
        let is_candidate = |other: &str| {
            let other_lowercase = other.to_lowercase();
            other_lowercase != itself && !self.is_tracked(other) && !self.is_analyzed(other)
        };
        beside_it(self.export, self.root, path, is_candidate)
    }
}

/// A file of the same folder with the same stem or the whole name and more, that `is_candidate` accepts and that has the
/// bytes that the base stores, whatever its line ends.
fn beside_it(
    export: &Path,
    root: &Path,
    path: &str,
    is_candidate: impl Fn(&str) -> bool,
) -> Option<String> {
    let stored = std::fs::read(export.join(path)).ok()?;
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name);
    let entries = std::fs::read_dir(root.join(folder)).ok()?;
    let names = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok());
    let with_folder = |other: String| {
        if folder.is_empty() {
            other
        } else {
            format!("{folder}/{other}")
        }
    };
    let (name, stem) = (name.to_lowercase(), stem.to_lowercase());
    let mut candidates = names
        .filter(|other| {
            let other = other.to_lowercase();
            let other_stem = Path::new(&other).file_stem().and_then(|stem| stem.to_str());
            other.starts_with(&name) || other_stem == Some(stem.as_str())
        })
        .map(with_folder)
        .filter(|other| is_candidate(other));
    candidates.find(|other| has_bytes(&root.join(other), &stored))
}

/// Line ends aside; a file more than twice as long or short is never read.
fn has_bytes(path: &Path, stored: &[u8]) -> bool {
    let length = std::fs::metadata(path).map_or(u64::MAX, |metadata| metadata.len());
    let fits = u64::try_from(stored.len()).is_ok_and(|stored| {
        length.saturating_mul(2) >= stored && length <= stored.saturating_mul(2)
    });
    let without_cr = |bytes: &[u8]| -> Vec<u8> {
        bytes
            .iter()
            .copied()
            .filter(|&byte| byte != b'\r')
            .collect()
    };
    let stored = stored.iter().filter(|&&byte| byte != b'\r');
    fits && std::fs::read(path).is_ok_and(|bytes| without_cr(&bytes).iter().eq(stored))
}

fn lowercase<'a>(paths: impl Iterator<Item = &'a str>) -> HashSet<String> {
    paths.map(str::to_lowercase).collect()
}

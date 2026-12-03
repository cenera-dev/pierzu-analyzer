//! The files that a change check leaves out of the comparison.

use crate::paths_on_disk::PathsOnDisk;
use pierzu_core::{AnalyzedFile, RepoPath};
use pierzu_lang::OverLimit;
use pierzu_report::NeedsHuman;

/// The files that are left out of the comparison: their code is in Git LFS, or they are over a safety limit.
pub struct LeftOut {
    /// Pointers in the base.
    lfs_in_base: Vec<RepoPath>,
    /// Files of the change that are pointers, or whose base or index entry is one.
    lfs_in_change: Vec<RepoPath>,
    /// Over a limit in the base, and in the change too or not: both sides are left out.
    over_limit_in_base: Vec<OverLimit>,
    /// Over a limit in the change only: the base is still read, so that code that goes over a limit is code that is no
    /// longer analyzed.
    over_limit_now: Vec<OverLimit>,
    /// The base may write a name in another case.
    over_limit_now_on_disk: PathsOnDisk,
}

impl LeftOut {
    pub fn new(
        [lfs_in_base, lfs_in_change]: [Vec<RepoPath>; 2],
        [over_limit_in_base, over_limit_now]: [Vec<OverLimit>; 2],
    ) -> Self {
        Self {
            over_limit_now_on_disk: over_limit_now.iter().map(|over| &over.file).collect(),
            lfs_in_base,
            lfs_in_change,
            over_limit_in_base,
            over_limit_now,
        }
    }

    fn over_limit(&self) -> impl Iterator<Item = &OverLimit> {
        self.over_limit_in_base.iter().chain(&self.over_limit_now)
    }

    pub fn paths(&self) -> impl Iterator<Item = &RepoPath> {
        let lfs = self.lfs_in_base.iter().chain(&self.lfs_in_change);
        lfs.chain(self.over_limit().map(|file| &file.file))
    }

    pub fn lfs_shown_in_change(&self, is_shown: impl Fn(&RepoPath) -> bool) -> usize {
        self.lfs_in_change
            .iter()
            .filter(|file| is_shown(file))
            .count()
    }

    pub fn has_over_limit(&self) -> bool {
        self.over_limit().next().is_some()
    }

    pub fn is_over_a_limit_now(&self, file: &RepoPath) -> bool {
        self.over_limit_now_on_disk.has(file)
    }

    /// Code of the base that is not analyzed any more, because the file is over a limit now: one change for a person,
    /// instead of the findings, tests and suppressions that look gone.
    pub fn over_a_limit_now(
        &self,
        base_files: &[AnalyzedFile],
        is_shown: impl Fn(&RepoPath) -> bool,
    ) -> Vec<NeedsHuman> {
        if self.over_limit_now.is_empty() {
            return Vec::new();
        }
        let in_base: PathsOnDisk = base_files.iter().map(AnalyzedFile::path).collect();
        let over_limit = self.over_limit_now.iter();
        let analyzed_before =
            over_limit.filter(|over| is_shown(&over.file) && in_base.has(&over.file));
        analyzed_before
            .map(|over| NeedsHuman {
                kind: "no_longer_analyzed",
                file: over.file.as_str().to_owned(),
                line: 0,
                message: format!("{} now, so it is not analyzed any more", over.limit),
            })
            .collect()
    }

    /// By path; a file over a limit on both sides is named with the limit of the base.
    pub fn over_limit_messages(&self, is_shown: impl Fn(&RepoPath) -> bool) -> Vec<String> {
        let mut over_limit: Vec<&OverLimit> = self
            .over_limit()
            .filter(|file| is_shown(&file.file))
            .collect();
        over_limit.sort_by(|a, b| a.file.cmp(&b.file));
        over_limit
            .into_iter()
            .map(|file| file.told("not compared"))
            .collect()
    }
}

//! `--base <ref>`: the change since the merge-base, which sets what is reported and, without a committed
//! baseline, what the findings are compared with.

use crate::analysis::{Analyzed, analyze_any};
use crate::config::FILE_NAME as CONFIG_FILE;
use pierzu_core::{AnalyzedFile, Baseline, Diff, DiffFile, Finding, RepoPath};
use pierzu_git::{ChangeKind, ChangedFile, Commit, GitError, Repo, exclusion};
use pierzu_lang::is_generated;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub struct PullRequest {
    repo: Repo,
    merge_base: Commit,
    diff: pierzu_git::Diff,
    /// Every path the change touches, relative to the repository root; for a rename, both.
    changed: BTreeSet<String>,
}

impl PullRequest {
    /// Git failures (no repository, a base that doesn't exist, a shallow clone) are tool errors.
    pub fn open(project_root: &Path, base: &str) -> Result<Self, String> {
        let repo = git(Repo::open(project_root))?;
        let merge_base = git(repo.merge_base(base))?;
        let diff = git(repo.changed_files(&merge_base))?;
        if diff.renames_skipped {
            eprintln!(
                "pierzu: warning: too many files changed for git to find renames; renamed files count as deleted and added"
            );
        }
        if git(repo.has_uncommitted_changes())? {
            eprintln!(
                "pierzu: warning: uncommitted changes are analyzed, but only files changed in commits since the merge-base are reported"
            );
        }
        let mut changed = BTreeSet::new();
        for file in &diff.files {
            changed.insert(file.path.clone());
            changed.extend(file.renamed_from().map(str::to_owned));
        }
        Ok(Self {
            repo,
            merge_base,
            diff,
            changed,
        })
    }

    pub fn changes(&self, file: &str) -> bool {
        self.changed.contains(file)
    }

    /// The files that count for the change's size, with their changed lines: under the analyzed path, not
    /// ignored by `pierzu.toml` (neither path of a rename), and not excluded by the spec (lock files, submodules,
    /// binary files, fixtures, build output, generated files).
    pub fn size(&self, head: &Analyzed) -> Result<Diff, String> {
        let head_commit = git(self.repo.commit("HEAD"))?;
        let mut files = Vec::new();
        for file in &self.diff.files {
            let paths_count = std::iter::once(file.path.as_str())
                .chain(file.renamed_from())
                .all(|path| head.contains_file(path) && !head.ignores(path));
            if !paths_count || exclusion(file, |_| false).is_some() {
                continue;
            }
            if self.is_generated(file, head, &head_commit)? {
                continue;
            }
            if let Some(lines) = file.lines {
                files.push(DiffFile {
                    path: file.path.clone(),
                    added: lines.added,
                    deleted: lines.deleted,
                });
            }
        }
        Ok(Diff { files })
    }

    /// A file the head's analysis loaded is known not to be generated; any other is read from git (from the
    /// merge-base when it was deleted).
    fn is_generated(
        &self,
        file: &ChangedFile,
        head: &Analyzed,
        head_commit: &Commit,
    ) -> Result<bool, String> {
        let loaded = RepoPath::new(&file.path)
            .is_ok_and(|path| AnalyzedFile::position(&head.loaded.files, &path).is_some());
        if loaded {
            return Ok(false);
        }
        let commit = if file.kind == ChangeKind::Deleted {
            &self.merge_base
        } else {
            head_commit
        };
        let bytes = self
            .repo
            .read_file(commit, &file.path)
            .map_err(|error| format!("{}: {error}", file.path))?;
        Ok(is_generated(&String::from_utf8_lossy(&bytes)))
    }

    /// The baseline of the merge-base: its files analyzed like the head's (same path, the head's `pierzu.toml`),
    /// so only code differences show. Also the head's files that exist at the merge-base but could not be fully
    /// measured there (parse errors, unreadable).
    pub fn base_baseline(&self, head: &Analyzed) -> Result<(Baseline, BTreeSet<String>), String> {
        let export = TempFolder::new()?;
        git(self.repo.export(&self.merge_base, export.path()))?;
        use_head_config(&head.project_root, export.path())?;
        let analyzed_path = export.path().join(&head.loaded.root_in_project);
        if !analyzed_path.exists() {
            return Ok((self.baseline_of(&[], head), BTreeSet::new()));
        }
        let base = analyze_any(&analyzed_path)?;
        let export_path = export.path().display().to_string();
        for error in &base.loaded.errors {
            let error = error.replace(&export_path, "<merge-base>");
            eprintln!("pierzu: warning: at the merge-base: {error}");
        }
        let measured: BTreeSet<&str> = base
            .loaded
            .files
            .iter()
            .map(|file| file.path().as_str())
            .collect();
        let unreadable = head
            .loaded
            .files
            .iter()
            .map(|file| file.path().as_str())
            .filter(|path| !measured.contains(path) && export.path().join(path).exists());
        let unmeasured = base
            .unparsed()
            .iter()
            .map(String::as_str)
            .chain(unreadable)
            .map(str::to_owned)
            .collect();
        Ok((self.baseline_of(&base.findings, head), unmeasured))
    }

    fn baseline_of(&self, findings: &[Finding], head: &Analyzed) -> Baseline {
        Baseline::new(
            findings,
            head.metric_versions.clone(),
            env!("CARGO_PKG_VERSION"),
            Some(self.merge_base.id().to_owned()),
        )
    }
}

fn git<T>(result: Result<T, GitError>) -> Result<T, String> {
    result.map_err(|error| error.to_string())
}

fn use_head_config(head_root: &Path, base_root: &Path) -> Result<(), String> {
    let (head, base) = (head_root.join(CONFIG_FILE), base_root.join(CONFIG_FILE));
    let result = if head.exists() {
        std::fs::copy(&head, &base).map(|_| ())
    } else if base.exists() {
        std::fs::remove_file(&base)
    } else {
        Ok(())
    };
    result.map_err(|error| format!("{}: {error}", base.display()))
}

/// A folder in the system temp folder, removed when dropped.
struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    fn new() -> Result<Self, String> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let name = format!("pierzu-base-{}-{nanos}", std::process::id());
        let path = std::env::temp_dir().join(name);
        if path.exists() {
            return Err(format!("{}: already exists", path.display()));
        }
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.path) {
            eprintln!(
                "pierzu: warning: {}: cannot remove the merge-base copy: {error}",
                self.path.display()
            );
        }
    }
}

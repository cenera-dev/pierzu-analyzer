//! `--changed-since`: what the working tree makes new or worse against the last commit in common with a reference.

use crate::analysis::{Analyzed, analyze_loaded, measured, read_project};
use crate::left_out::LeftOut;
use crate::marks::marks;
use crate::no_longer_analyzed::no_longer_analyzed;
use crate::paths_on_disk::PathsOnDisk;
use crate::weakened_tests::weakened;
use pierzu_config::Config;
use pierzu_core::{AnalyzedFile, BlockCounts, ComparedCode, Finding, RepoPath, compare_shown};
use pierzu_core::{Mark, MarkKind};
use pierzu_git::{Commit, Export, Index, NotFiles, Repository, is_lfs_pointer};
use pierzu_lang::{Loaded, OverLimit, language_for_path, project_root};
use pierzu_metrics::block_counts;
use pierzu_report::{ComparedReport, Measured, NeedsHuman};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What an analysis reads besides the source files.
const PROJECT_FILES: [&str; 4] = ["pierzu.toml", ".gitignore", "Cargo.toml", "CACHEDIR.TAG"];

pub struct Comparison {
    pub report: String,
    pub is_worse: bool,
    pub needs_human: bool,
    pub has_files: bool,
    /// Of the change side.
    pub measured: Measured,
}

/// `render` writes the report.
pub fn compare_with(
    path: &Path,
    reference: &str,
    render: impl FnOnce(&ComparedReport) -> Result<String, String>,
) -> Result<Comparison, String> {
    let root = project_root(path);
    let real_root = real(&root)?;
    let shown = path_in_project(path, &real_root)?;
    let repository = open(&root, &real_root)?;
    let index = index_without_conflicts(&repository)?;
    let (commit, export) = export_base(&repository, reference, &real_root)?;
    let (config, mut needs_human) = settings(&export, commit.id(), &root)?;
    let git = (&repository, &index, &export);
    let (base, change, left_out) = sides([export.path(), &root], &config, git)?;
    let is_shown = |file: &RepoPath| Path::new(file.as_str()).starts_with(&shown);
    let paths = all_paths([&base, &change], &left_out);
    check_has_code(path, &shown, paths, is_shown)?;
    let regressions = compare_shown(&base.code(), &change.code(), |one| is_shown(one.file()));
    let is_compared = |file: &RepoPath| is_shown(file) && !left_out.is_over_a_limit_now(file);
    needs_human.extend(left_out.over_a_limit_now(base.files(), is_shown));
    needs_human.extend(changes_for_a_human(
        [export.path(), &root],
        [&base, &change],
        (&export.ids, &index),
        is_compared,
    ));
    let files = [base.files(), change.files()];
    needs_human.extend(weakened(files, &config, is_compared));
    let measured = measured(&change.analyzed.loaded);
    let report = render(&ComparedReport {
        needs_human: &needs_human,
        tool_version: env!("CARGO_PKG_VERSION"),
        reference,
        base: commit.id(),
        regressions: &regressions,
        files_in_git_lfs: left_out.lfs_shown_in_change(is_shown),
        not_compared: &left_out.over_limit_messages(is_shown),
        measured: &measured,
        configuration: &change.analyzed.configuration,
        export_macros: &change.analyzed.loaded.export_macros,
    })?;
    Ok(Comparison {
        report,
        is_worse: regressions.iter().any(|regression| regression.fails()),
        has_files: !change.files().is_empty() || left_out.has_over_limit(),
        needs_human: !needs_human.is_empty(),
        measured,
    })
}

/// The commit in common with `reference`, written to a temporary folder.
fn export_base(
    repository: &Repository,
    reference: &str,
    real_root: &Path,
) -> Result<(Commit, Export), String> {
    let commit = repository
        .merge_base(reference)
        .map_err(|error| error.to_string())?;
    check_temporary_folder(real_root)?;
    let export = repository
        .export(&commit, is_read)
        .map_err(|error| error.to_string())?;
    Ok((commit, export))
}

/// The paths that Git stores as a Git LFS pointer.
struct StoredInGitLfs<'a> {
    base: &'a BTreeSet<String>,
    index: BTreeSet<String>,
}

impl<'a> StoredInGitLfs<'a> {
    fn read(
        repository: &Repository,
        (index, base): (&Index, &'a Export),
        root: &Path,
    ) -> Result<Self, String> {
        // A file of a sparse checkout that is not on the disk is not analyzed, and in a partial clone Git would download it.
        let is_on_disk = |path: &str| is_read(path) && root.join(path).is_file();
        let index = repository.files_in_git_lfs(index, base, is_on_disk);
        Ok(Self {
            base: &base.in_git_lfs,
            index: index.map_err(|error| error.to_string())?,
        })
    }

    fn is_in_base(&self, file: &AnalyzedFile) -> bool {
        self.base.contains(file.path().as_str())
    }

    fn pointers_of_base(&self, files: &[AnalyzedFile]) -> Vec<RepoPath> {
        let pointers = files.iter().filter(|file| self.is_in_base(file));
        pointers.map(|file| file.path().clone()).collect()
    }

    /// Without the files over a limit in the base: that limit leaves them out, also when the index has a pointer now.
    fn and_index_pointers(
        &self,
        pointers_in_base: &[RepoPath],
        over_base_limit: &PathsOnDisk,
    ) -> PathsOnDisk {
        let base = pointers_in_base.iter().map(RepoPath::as_str);
        let index = self.index.iter().map(String::as_str);
        base.chain(index.filter(|path| !over_base_limit.contains(path)))
            .collect()
    }
}

/// Both sides, without what is not the project's code: other repositories, links, and files in Git LFS, whose code is
/// not in Git; and without the files over a safety limit.
///
/// A file that is a pointer only in the working tree or the index, or over a limit only in the working tree, keeps its
/// base: code with findings that moves into Git LFS or goes over a limit is then a file that is no longer analyzed.
fn sides(
    [base_root, root]: [&Path; 2],
    config: &Config,
    (repository, index, export): (&Repository, &Index, &Export),
) -> Result<(Side, Side, LeftOut), String> {
    let stored_in_lfs = StoredInGitLfs::read(repository, (index, export), root)?;
    let (base, mut change) = load_sides([base_root, root], config)?;
    let pointers_in_base = stored_in_lfs.pointers_of_base(&base.files);
    let base = analyze_loaded(base, config, None, |file| !stored_in_lfs.is_in_base(file));
    let base = Side::new(base, |_| false)?;
    let over_limit_in_base = base.analyzed.loaded.over_limit.clone();
    let base_code = base.files().iter().map(AnalyzedFile::path);
    let base_code = base_code.chain(over_limit_in_base.iter().map(|file| &file.file));
    let others = OtherCode::new(root, &index.not_files, base_code.chain(&pointers_in_base));
    // Not named, and their lines do not count as not measured: other code is not the project's, and a file in Git LFS is
    // counted as one.
    change.leave_out_over_limit(|file| others.has(&file.file));
    let over_base_limit: PathsOnDisk = over_limit_in_base.iter().map(|file| &file.file).collect();
    let stored_as_pointer = stored_in_lfs.and_index_pointers(&pointers_in_base, &over_base_limit);
    let lfs_over_limit = change.leave_out_over_limit(|file| stored_as_pointer.has(&file.file));
    let over_limit_now = change
        .over_limit
        .iter()
        .filter(|file| !over_base_limit.has(&file.file));
    let over_limit_now: Vec<OverLimit> = over_limit_now.cloned().collect();
    let is_in_git_lfs = |file: &AnalyzedFile| {
        let source = file.parsed().source().as_bytes();
        let left_out = is_lfs_pointer(source) || stored_as_pointer.has(file.path());
        left_out && !others.has(file.path()) && !over_base_limit.has(file.path())
    };
    let lfs_files_of_change = change.files.iter().filter(|file| is_in_git_lfs(file));
    let lfs_files_of_change: Vec<RepoPath> = lfs_files_of_change
        .map(|file| file.path().clone())
        .chain(lfs_over_limit.into_iter().map(|file| file.file))
        .collect();
    let left_out_for_lfs: HashSet<&RepoPath> = lfs_files_of_change.iter().collect();
    let is_compared = |file: &AnalyzedFile| {
        let path = file.path();
        !left_out_for_lfs.contains(path) && !others.has(path) && !over_base_limit.has(path)
    };
    let is_left_out = |error: &str| others.has_error(error);
    let change = analyze_loaded(change, config, Some(base.files()), is_compared);
    let change = Side::new(change, is_left_out)?;
    let left_out = LeftOut::new(
        [pointers_in_base, lfs_files_of_change],
        [over_limit_in_base, over_limit_now],
    );
    Ok((base, change, left_out))
}

/// With the export macros of both sides, so that a change that adds one reads its uses and the base reads the same names.
fn load_sides([base_root, root]: [&Path; 2], config: &Config) -> Result<(Loaded, Loaded), String> {
    let (base, change) = rayon::join(
        || read_project(base_root, config),
        || read_project(root, config),
    );
    let (base, change) = (base?, change?);
    let ignore = &config.ignore;
    let macros = base.macros(ignore).merged(change.macros(ignore));
    let ignored_macros = config.parsing.ignored_macros_with_exports_of(&macros);
    Ok(rayon::join(
        || base.parse(ignored_macros.clone()),
        || change.parse(ignored_macros.clone()),
    ))
}

struct Side {
    analyzed: Analyzed,
    blocks: BlockCounts,
}

impl Side {
    /// Of the files that the analysis compares. A file that cannot be read leaves the comparison in doubt, unless it is one
    /// that `is_left_out` says is not compared.
    fn new(analyzed: Analyzed, is_left_out: impl Fn(&str) -> bool) -> Result<Self, String> {
        let mut errors = analyzed.loaded.errors.iter();
        if let Some(error) = errors.find(|error| !is_left_out(error)) {
            return Err(error.clone());
        }
        Ok(Self {
            blocks: block_counts(&analyzed.loaded.files),
            analyzed,
        })
    }

    fn files(&self) -> &[AnalyzedFile] {
        &self.analyzed.loaded.files
    }

    fn code(&self) -> ComparedCode<'_> {
        ComparedCode {
            files: self.files(),
            findings: &self.analyzed.findings,
            blocks: &self.blocks,
        }
    }
}

/// The files of both sides, and those left out of the comparison.
fn all_paths<'a>(
    sides: [&'a Side; 2],
    left_out: &'a LeftOut,
) -> impl Iterator<Item = &'a RepoPath> {
    let files = sides.into_iter().flat_map(Side::files);
    files.map(AnalyzedFile::path).chain(left_out.paths())
}

/// A path other than the root without code on either side is a mistake, which must not look like a clean run.
fn check_has_code<'a>(
    path: &Path,
    shown: &Path,
    mut files: impl Iterator<Item = &'a RepoPath>,
    is_shown: impl Fn(&RepoPath) -> bool,
) -> Result<(), String> {
    if shown.as_os_str().is_empty() || files.any(is_shown) {
        return Ok(());
    }
    Err(format!(
        "{}: no Rust or C++ files to compare, in the base or now (an ignored folder has none)",
        path.display()
    ))
}

/// Production code with findings in the base that is test code now.
fn made_test_code(
    [base, change]: [&Side; 2],
    (in_units, in_files): (&HashSet<(&RepoPath, &str)>, &HashSet<&RepoPath>),
    is_shown: impl Fn(&RepoPath) -> bool,
) -> Vec<NeedsHuman> {
    let had_findings = |file: &RepoPath, unit: Option<&str>| {
        unit.map_or(in_files.contains(file), |unit| {
            in_units.contains(&(file, unit))
        })
    };
    pierzu_core::became_test_code(base.files(), change.files(), had_findings)
        .into_iter()
        .filter(|place| is_shown(&place.file))
        .map(|place| NeedsHuman {
            kind: "became_test_code",
            file: place.file.as_str().to_owned(),
            line: place.line,
            message: format!(
                "{} was production code and is test code now, which most metrics leave out",
                place.what
            ),
        })
        .collect()
}

/// Those in the files shown.
fn changes_for_a_human(
    [base_root, root]: [&Path; 2],
    [base, change]: [&Side; 2],
    (base_ids, index): (&HashMap<String, String>, &Index),
    is_shown: impl Fn(&RepoPath) -> bool,
) -> Vec<NeedsHuman> {
    let findings = &base.analyzed.findings;
    let in_units: HashSet<(&RepoPath, &str)> = findings
        .iter()
        .map(|one| (one.file(), one.unit()))
        .collect();
    let in_files: HashSet<&RepoPath> = findings.iter().map(Finding::file).collect();
    // A file or a function without findings hides none when it is no longer analyzed.
    let is_reported = |path: &RepoPath| is_shown(path) && in_files.contains(path);
    let mut needs_human = no_longer_analyzed(
        [base_root, root],
        [base.files(), change.files()],
        (base_ids, index),
        is_reported,
    );
    needs_human.extend(made_test_code(
        [base, change],
        (&in_units, &in_files),
        &is_shown,
    ));
    // Such a file with fewer tests is one change for a person, not a list of tests that look gone.
    let is_counted = |mark: &Mark| {
        mark.kind != MarkKind::Test || !reads_less(&mark.file, [base.files(), change.files()])
    };
    let (before, uncounted_before): (Vec<Mark>, Vec<Mark>) =
        marks(base.files()).into_iter().partition(is_counted);
    let (after, uncounted_after): (Vec<Mark>, Vec<Mark>) =
        marks(change.files()).into_iter().partition(is_counted);
    needs_human.extend(uncounted_tests(
        &uncounted_before,
        &uncounted_after,
        &is_shown,
    ));
    let found = pierzu_core::needs_human(&before, &after, &is_shown).into_iter();
    needs_human.extend(found.filter(|mark| is_shown(&mark.file)).map(needing_human));
    needs_human
}

/// Where the parser reads less than in the base, tests and assertions that it no longer reads may still be there.
pub fn reads_less(path: &RepoPath, [base, change]: [&[AnalyzedFile]; 2]) -> bool {
    let unreadable = |files: &[AnalyzedFile]| {
        let at = AnalyzedFile::position(files, path)?;
        Some(files[at].parsed().unreadable_line_count())
    };
    let lines = unreadable(base).zip(unreadable(change));
    lines.is_some_and(|(before, now)| now > before)
}

/// Per file, the tests that cannot be counted, when the change has fewer of them than the base.
fn uncounted_tests(
    before: &[Mark],
    after: &[Mark],
    is_shown: impl Fn(&RepoPath) -> bool,
) -> Vec<NeedsHuman> {
    let now = per_file(after);
    let fewer = per_file(before).into_iter().filter_map(|(file, count)| {
        let gone = count.saturating_sub(now.get(file).copied().unwrap_or(0));
        (gone > 0 && is_shown(file)).then_some((file, gone))
    });
    fewer
        .map(|(file, gone)| NeedsHuman {
            kind: MarkKind::Test.name(),
            file: file.as_str().to_owned(),
            line: 0,
            message: format!(
                "the parser reads less of it than before, and it has {gone} fewer tests: they cannot be counted"
            ),
        })
        .collect()
}

fn per_file(marks: &[Mark]) -> BTreeMap<&RepoPath, usize> {
    let mut per_file = BTreeMap::new();
    for mark in marks {
        *per_file.entry(&mark.file).or_default() += 1;
    }
    per_file
}

const CONFIGURATION: &str = "pierzu.toml";

/// The base's settings count for both sides, so that a weaker threshold in the change hides nothing. A change that
/// edits `pierzu.toml` must leave it valid; when it edits one that is not valid in the base, both sides use the default
/// settings. Also gives the change of `pierzu.toml` that a person must look at, if there is one.
fn settings(export: &Export, base: &str, root: &Path) -> Result<(Config, Vec<NeedsHuman>), String> {
    let metrics = pierzu_metrics::all();
    let change = configuration_change(export.path(), root)?;
    if change.is_some() {
        Config::load(root, &metrics)?;
    }
    let (config, what) = match (Config::load(export.path(), &metrics), change) {
        (Ok(config), what) => (config, what.map(str::to_owned)),
        (Err(error), None) => return Err(in_the_base(error, export, base)),
        (Err(_), Some(what)) => (
            Config::default(),
            Some(format!(
                "{what}; Pierzu cannot read it in the commit in common, so both sides use the default settings"
            )),
        ),
    };
    let changed = what.map(|what| NeedsHuman {
        kind: "configuration",
        file: CONFIGURATION.to_owned(),
        line: 0,
        message: format!("{what}; it counts from the next comparison, once it is on the reference"),
    });
    Ok((config, changed.into_iter().collect()))
}

fn configuration_change(base: &Path, root: &Path) -> Result<Option<&'static str>, String> {
    let read = |folder: &Path| match std::fs::read_to_string(folder.join(CONFIGURATION)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{CONFIGURATION}: {error}")),
    };
    Ok(match (read(base)?, read(root)?) {
        (None, None) => None,
        (Some(before), Some(after)) if pierzu_config::same_settings(&before, &after) => None,
        (None, Some(_)) => Some("it is new"),
        (Some(_), None) => Some("it is deleted"),
        _ => Some("it changed"),
    })
}

fn needing_human(mark: &Mark) -> NeedsHuman {
    let key = &mark.key;
    let message = match mark.kind {
        MarkKind::SuppressionComment => format!("a `pierzu-ignore` comment more: `{key}`"),
        MarkKind::LintSuppression => format!("`{key}` is switched off once more"),
        MarkKind::SkippedTest => format!("a test more is skipped: `{key}`"),
        MarkKind::Test => {
            format!("the test `{key}` is gone, and there are fewer tests than before")
        }
    };
    NeedsHuman {
        kind: mark.kind.name(),
        file: mark.file.as_str().to_owned(),
        line: mark.line,
        message,
    }
}

fn index_without_conflicts(repository: &Repository) -> Result<Index, String> {
    let index = repository.index().map_err(|error| error.to_string())?;
    if index.has_conflicts {
        return Err("there are unmerged files; resolve the conflicts first".to_owned());
    }
    Ok(index)
}

fn real(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// The real path, because the same one can be written in many ways (another case, a link), with the names that the files
/// have on the disk. A path that the change deleted can only be written as the base has it.
fn path_in_project(path: &Path, real_root: &Path) -> Result<PathBuf, String> {
    let as_written = || {
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty());
        let parent = parent
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok::<_, String>(parent.join(path.file_name().unwrap_or_default()))
    };
    let path = if path.exists() {
        real(path)?
    } else {
        as_written()?
    };
    let inside = path.strip_prefix(real_root).map(Path::to_path_buf);
    inside.map_err(|_| format!("{}: it is outside the project", path.display()))
}

/// The repository of the project, which Git and Pierzu must find at the same place.
fn open(root: &Path, real_root: &Path) -> Result<Repository, String> {
    let repository = Repository::open(root).map_err(|error| error.to_string())?;
    if real(repository.root())? == real_root {
        return Ok(repository);
    }
    Err(format!(
        "the root of the repository is {}, but that of the project is {}",
        repository.root().display(),
        root.display()
    ))
}

/// The base is written there: inside the project it would be a part of the change.
fn check_temporary_folder(real_root: &Path) -> Result<(), String> {
    let temporary = std::env::temp_dir();
    if !real(&temporary)?.starts_with(real_root) {
        return Ok(());
    }
    Err(format!(
        "the temporary folder {} is inside the project; set TMPDIR (TEMP on Windows) to another one",
        temporary.display()
    ))
}

fn in_the_base(error: String, export: &Export, base: &str) -> String {
    let folder = export.path().display().to_string();
    let error = error.replace(&folder, "");
    let error = error.trim_start_matches(['/', '\\']);
    format!("{error} (in the base, the commit {base}: correct it there first)")
}

fn is_read(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    PROJECT_FILES.contains(&name) || language_for_path(Path::new(path)).is_some()
}

/// What is in the folder of the project but is not its code: links, which some systems check out as a file with the
/// target in it, and the files of other repositories.
struct OtherCode<'a> {
    root: &'a Path,
    links: PathsOnDisk,
    submodules: PathsOnDisk,
    folders_with_base_code: HashSet<&'a Path>,
    known: RefCell<HashMap<PathBuf, bool>>,
}

impl<'a> OtherCode<'a> {
    fn new(root: &'a Path, not_files: &NotFiles, base: impl Iterator<Item = &'a RepoPath>) -> Self {
        let paths = base.map(|path| Path::new(path.as_str()));
        Self {
            root,
            links: not_files.links.iter().map(String::as_str).collect(),
            submodules: not_files.submodules.iter().map(String::as_str).collect(),
            folders_with_base_code: paths.flat_map(|path| path.ancestors().skip(1)).collect(),
            known: RefCell::new(HashMap::new()),
        }
    }

    /// Whether an error of the analysis is about a file that is not compared: it starts with its path.
    fn has_error(&self, error: &str) -> bool {
        let path = error.split(": ").next().map(Path::new);
        let inside = path.and_then(|path| path.strip_prefix(self.root).ok());
        let file = inside.and_then(|path| RepoPath::new(path).ok());
        file.is_some_and(|file| self.has(&file))
    }

    fn has(&self, file: &RepoPath) -> bool {
        self.links.has(file) || {
            let folders = Path::new(file.as_str()).ancestors().skip(1);
            let mut folders = folders.filter(|folder| !folder.as_os_str().is_empty());
            folders.any(|folder| self.is_known_other_repository(folder))
        }
    }

    /// The answer for a folder is asked for each file below it.
    fn is_known_other_repository(&self, folder: &Path) -> bool {
        if let Some(&known) = self.known.borrow().get(folder) {
            return known;
        }
        let answer = self.is_other_repository(folder);
        self.known.borrow_mut().insert(folder.to_path_buf(), answer);
        answer
    }

    /// A folder with code in the base is of the project whatever is in it, or else `git init` would hide a change.
    fn is_other_repository(&self, folder: &Path) -> bool {
        let is_submodule = || {
            folder
                .to_str()
                .is_some_and(|path| self.submodules.contains(path))
        };
        let is_nested = || {
            !self.folders_with_base_code.contains(folder)
                && self.root.join(folder).join(".git").exists()
        };
        is_submodule() || is_nested()
    }
}

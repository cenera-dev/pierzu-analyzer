use crate::TemporaryFolder;
use crate::command::{Git, GitError};
use crate::export_path::can_be_written;
use crate::reference::Reference;
use std::collections::{BTreeSet, HashMap};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const SUBMODULE: &[u8] = b"160000";
const SYMBOLIC_LINK: &[u8] = b"120000";

#[derive(Debug)]
pub struct Repository {
    root: PathBuf,
    git_folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(String);

impl Commit {
    pub fn id(&self) -> &str {
        &self.0
    }
}

/// The entries of a commit or an index that are not files of the repository. Paths from the root, with `/`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct NotFiles {
    pub submodules: BTreeSet<String>,
    pub links: BTreeSet<String>,
}

impl NotFiles {
    fn of(entries: &[Entry<'_>]) -> Self {
        let paths = |mode: &[u8]| {
            let entries = entries.iter().filter(|entry| entry.mode == mode);
            entries
                .map(|entry| String::from_utf8_lossy(entry.path).into_owned())
                .collect()
        };
        Self {
            submodules: paths(SUBMODULE),
            links: paths(SYMBOLIC_LINK),
        }
    }
}

/// Files of a commit, as Git stores them: no line ends or filters of a checkout. Deleted when dropped.
#[derive(Debug)]
pub struct Export {
    folder: TemporaryFolder,
    pub not_files: NotFiles,
    /// The id of the content of each file of the commit, by path.
    pub ids: HashMap<String, String>,
}

impl Export {
    /// It has an empty `.git` folder, so it is the root of its own project.
    pub fn path(&self) -> &Path {
        self.folder.path()
    }
}

/// What the next commit has, with what the change adds.
#[derive(Debug)]
pub struct Index {
    pub not_files: NotFiles,
    /// Its files, from the root, with `/`.
    pub files: Vec<IndexFile>,
    pub has_conflicts: bool,
}

#[derive(Debug)]
pub struct IndexFile {
    pub path: String,
    /// The id of its content, as in a commit.
    pub id: String,
}

/// A line of `ls-tree` (`<mode> <type> <id>`) or of `ls-files --stage` (`<mode> <id> <stage>`).
struct Entry<'output> {
    mode: &'output [u8],
    second_field: &'output [u8],
    third_field: &'output [u8],
    path: &'output [u8],
}

impl<'output> Entry<'output> {
    fn content_id_in_commit(&self) -> &'output [u8] {
        self.third_field
    }

    fn content_id_in_index(&self) -> &'output [u8] {
        self.second_field
    }

    fn stage_in_index(&self) -> &'output [u8] {
        self.third_field
    }

    fn is_file(&self) -> bool {
        self.mode != SUBMODULE && self.mode != SYMBOLIC_LINK
    }
}

impl Repository {
    /// The repository that holds `path`, a folder that exists.
    pub fn open(path: &Path) -> Result<Self, GitError> {
        let ask = |question: &str| folder(&Git::new(path, "rev-parse").args([question]).output()?);
        Ok(Self {
            root: ask("--show-toplevel")?,
            git_folder: ask("--absolute-git-dir")?,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The last commit that `reference` and `HEAD` have in common.
    pub fn merge_base(&self, reference: &str) -> Result<Commit, GitError> {
        let unknown = || GitError::UnknownCommit(reference.to_owned());
        let shallow = self
            .git("rev-parse")
            .args(["--is-shallow-repository"])
            .output()?;
        if shallow != b"false\n" {
            return Err(GitError::Shallow);
        }
        if self.resolved("HEAD^{commit}")?.is_none() {
            return Err(GitError::NoCommitYet);
        }
        let parts = Reference::new(reference).ok_or_else(unknown)?;
        let start = self.id(&parts, reference)?.ok_or_else(unknown)?;
        let commit = self
            .resolved(&format!("{start}{}^{{commit}}", parts.steps))?
            .ok_or_else(unknown)?;
        self.git("merge-base")
            .args(["--", &commit, "HEAD"])
            .answer()?
            .map(Commit)
            .ok_or_else(|| GitError::NoMergeBase(reference.to_owned()))
    }

    /// A name never goes to Git: it takes the first meaning, so a tag, a file in `.git` or, on some systems, a name that
    /// differs only in case could take the place of a branch. `HEAD` goes, because it is a file of Git itself.
    fn id(&self, parts: &Reference<'_>, reference: &str) -> Result<Option<String>, GitError> {
        if parts.name == "HEAD" {
            return Ok(Some(parts.name.to_owned()));
        }
        if parts.is_full_id() {
            let id = parts.name.to_ascii_lowercase();
            return Ok(self.resolved(&id)?.filter(|found| *found == id));
        }
        let known = parts.refs();
        let list = self
            .git("for-each-ref")
            .args(["--format=%(objectname) %(refname) %(symref)"])
            .args(&known)
            .output()?;
        let mut found = list.split(|&byte| byte == b'\n').filter_map(|line| {
            let (id, rest) = split_at_byte(line, b' ')?;
            let (name, target) = split_at_byte(rest, b' ')?;
            let is_known = known.iter().any(|one| one.as_bytes() == name);
            is_known.then_some((id, target.is_empty()))
        });
        match (found.next(), found.next()) {
            (Some((id, true)), None) => Ok(Some(utf8(id)?.to_owned())),
            // Git finds the target of a symbolic one by its name.
            (None | Some((_, false)), None) => Ok(None),
            _ => Err(GitError::Ambiguous(reference.to_owned())),
        }
    }

    fn resolved(&self, name: &str) -> Result<Option<String>, GitError> {
        self.git("rev-parse")
            .args(["--verify", "--quiet", name])
            .answer()
    }

    /// Writes the files of `commit` that `wanted` accepts to a new temporary folder. Links are left out. In a
    /// partial clone Git downloads what it does not have, as for any other command.
    pub fn export(
        &self,
        commit: &Commit,
        wanted: impl Fn(&str) -> bool,
    ) -> Result<Export, GitError> {
        let tree = self
            .git("ls-tree")
            .args(["-r", "-z", commit.id()])
            .output()?;
        let entries = entries(&tree)?;
        let mut files = Vec::new();
        for entry in entries.iter().filter(|entry| entry.is_file()) {
            if wanted(&String::from_utf8_lossy(entry.path)) {
                let path = utf8(entry.path)?;
                if !can_be_written(path) {
                    return Err(GitError::Path(path.to_owned()));
                }
                files.push((path, utf8(entry.content_id_in_commit())?));
            }
        }
        let ids: String = files.iter().map(|(_, id)| format!("{id}\n")).collect();
        let stored = self
            .git("cat-file")
            .args(["--batch"])
            .input(ids.into_bytes())
            .output_so_far()?;
        let folder = TemporaryFolder::new().map_err(GitError::TemporaryFiles)?;
        let mut rest = stored.as_slice();
        let mut folders = BTreeSet::new();
        for (path, id) in files {
            let content = next_blob(&mut rest, id)?;
            write_new(folder.path(), path, content, &mut folders).map_err(|error| {
                match error.kind() {
                    ErrorKind::AlreadyExists => GitError::Path(path.to_owned()),
                    _ => GitError::TemporaryFiles(error),
                }
            })?;
        }
        std::fs::create_dir(folder.path().join(".git")).map_err(GitError::TemporaryFiles)?;
        let ids = entries.iter().filter(|entry| entry.is_file()).map(|entry| {
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            (text(entry.path), text(entry.content_id_in_commit()))
        });
        Ok(Export {
            folder,
            ids: ids.collect(),
            not_files: NotFiles::of(&entries),
        })
    }

    pub fn index(&self) -> Result<Index, GitError> {
        let output = self.git("ls-files").args(["--stage", "-z"]).output()?;
        let entries = entries(&output)?;
        Ok(Index {
            not_files: NotFiles::of(&entries),
            files: entries
                .iter()
                .filter(|entry| entry.is_file())
                .map(|entry| IndexFile {
                    path: String::from_utf8_lossy(entry.path).into_owned(),
                    id: String::from_utf8_lossy(entry.content_id_in_index()).into_owned(),
                })
                .collect(),
            has_conflicts: entries.iter().any(|entry| entry.stage_in_index() != b"0"),
        })
    }

    fn git(&self, name: &str) -> Git {
        Git::in_known_repository(&self.git_folder, &self.root, name)
    }
}

/// The lines of `ls-tree` and of `ls-files --stage`: the mode first, the path after a tab, a zero at the end.
fn entries(output: &[u8]) -> Result<Vec<Entry<'_>>, GitError> {
    let mut entries = Vec::new();
    let mut rest = output;
    while !rest.is_empty() {
        let (line, after) = split_at_byte(rest, 0).ok_or_else(|| unexpected("ls", rest))?;
        let (about, path) = split_at_byte(line, b'\t').ok_or_else(|| unexpected("ls", line))?;
        let mut fields = about.split(|&byte| byte == b' ');
        let mut next = || fields.next().ok_or_else(|| unexpected("ls", line));
        let (mode, second_field, third_field) = (next()?, next()?, next()?);
        entries.push(Entry {
            mode,
            second_field,
            third_field,
            path,
        });
        rest = after;
    }
    Ok(entries)
}

/// The output of `cat-file --batch` for one blob: `<id> blob <size>`, a line end, the bytes, a line end.
fn next_blob<'output>(rest: &mut &'output [u8], id: &str) -> Result<&'output [u8], GitError> {
    let (header, after) =
        split_at_byte(rest, b'\n').ok_or_else(|| unexpected("cat-file", id.as_bytes()))?;
    let found = utf8(header)?
        .strip_prefix(id)
        .and_then(|about| about.strip_prefix(" blob "))
        .and_then(|size| size.parse().ok())
        .and_then(|size| after.split_at_checked(size))
        .and_then(|(content, end)| Some((content, end.strip_prefix(b"\n")?)));
    let (content, next) = found.ok_or_else(|| unexpected("cat-file", header))?;
    *rest = next;
    Ok(content)
}

fn folder(answer: &[u8]) -> Result<PathBuf, GitError> {
    let line = answer.strip_suffix(b"\n").unwrap_or(answer);
    let folder = PathBuf::from(utf8(line)?);
    if folder.is_absolute() && folder.is_dir() {
        Ok(folder)
    } else {
        Err(unexpected("rev-parse", answer))
    }
}

fn unexpected(command: &str, answer: &[u8]) -> GitError {
    GitError::Failed {
        command: command.to_owned(),
        message: format!(
            "unexpected or incomplete answer: {}",
            String::from_utf8_lossy(answer)
        ),
    }
}

fn split_at_byte(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let mut parts = bytes.splitn(2, |&byte| byte == separator);
    Some((parts.next()?, parts.next()?))
}

/// A file or a folder that exists and was not made for exactly this name is an error: two names that differ only in
/// case are one on some systems.
fn write_new<'path>(
    root: &Path,
    path: &'path str,
    content: &[u8],
    folders: &mut BTreeSet<&'path str>,
) -> std::io::Result<()> {
    for (end, _) in path.match_indices('/') {
        let (folder, _) = path.split_at(end);
        if folders.insert(folder) {
            std::fs::create_dir(root.join(folder))?;
        }
    }
    std::fs::File::create_new(root.join(path))?.write_all(content)
}

fn utf8(bytes: &[u8]) -> Result<&str, GitError> {
    std::str::from_utf8(bytes)
        .map_err(|_| GitError::NotUtf8(String::from_utf8_lossy(bytes).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_is_not_one_folder_is_an_error() {
        let here = std::env::current_dir().unwrap();
        let text = here.to_str().unwrap();
        assert_eq!(folder(format!("{text}\n").as_bytes()).unwrap(), here);
        let missing = format!("{text}/no-such-folder\n");
        let two = format!("--option\n{text}\n");
        for answer in ["", "\n", ".\n", &missing, &two] {
            assert!(folder(answer.as_bytes()).is_err(), "{answer}");
        }
    }

    #[test]
    fn a_file_is_never_written_over_another() {
        let folder = TemporaryFolder::new().unwrap();
        let folders = &mut BTreeSet::new();
        let mut write = |path, text| write_new(folder.path(), path, text, folders);
        write("in/a.rs", b"one").unwrap();
        write("in/deep/b.rs", b"b").unwrap();
        assert!(write("in/a.rs", b"two").is_err());
        let text = std::fs::read(folder.path().join("in/a.rs")).unwrap();
        assert_eq!(text, b"one");
        let is_one_folder = folder.path().join("IN").exists();
        assert_eq!(write("IN/c.rs", b"c").is_err(), is_one_folder);
    }

    #[test]
    fn blobs_are_read_one_after_the_other() {
        let mut rest: &[u8] = b"aa blob 3\nx\ny\nbb blob 0\n\n";
        assert_eq!(next_blob(&mut rest, "aa").unwrap(), b"x\ny");
        assert_eq!(next_blob(&mut rest, "bb").unwrap(), b"");
        assert!(rest.is_empty());
    }

    #[test]
    fn an_answer_that_is_cut_or_is_not_the_blob_is_an_error() {
        for answer in [
            "",
            "aa",
            "aa missing\n",
            "aa tree 1\nx\n",
            "bb blob 1\nx\n",
            "aa blob 9\nx\n",
            "aa blob 1\nx",
            "aa blob 1\nxy",
        ] {
            assert!(next_blob(&mut answer.as_bytes(), "aa").is_err(), "{answer}");
        }
        assert!(entries(b"100644 blob aa\ta.rs").is_err());
        assert!(entries(b"100644 blob aa\0").is_err());
    }
}

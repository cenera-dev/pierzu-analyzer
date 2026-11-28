//! Files changed between a commit and `HEAD`, with added/deleted line counts.

use crate::{Commit, GitError, Repo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    /// Moved from `from` (possibly with edits, which the line counts show).
    Renamed {
        from: String,
    },
}

/// What kind of tree entry changed (at `HEAD`; for a deleted entry, what it was).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    /// A normal or executable file.
    Regular,
    /// Its contents are the link target.
    Symlink,
    /// A gitlink: its "lines" are git's `Subproject commit <id>` text, not file contents.
    Submodule,
}

impl FileType {
    pub(crate) fn from_mode(mode: &str) -> FileType {
        match mode {
            "160000" => FileType::Submodule,
            "120000" => FileType::Symlink,
            _ => FileType::Regular,
        }
    }
}

/// As counted by `git diff --numstat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCounts {
    pub added: usize,
    pub deleted: usize,
}

/// One changed file. `path` is where the file is at `HEAD` (for a deleted file, where it was).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    pub kind: ChangeKind,
    pub file_type: FileType,
    /// `None` for a binary file: git doesn't count its lines.
    pub lines: Option<LineCounts>,
}

impl ChangedFile {
    pub fn is_binary(&self) -> bool {
        self.lines.is_none()
    }

    /// The path a renamed file had at the start of the change.
    pub fn renamed_from(&self) -> Option<&str> {
        match &self.kind {
            ChangeKind::Renamed { from } => Some(from),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    /// Sorted by path.
    pub files: Vec<ChangedFile>,
    /// Git gave up looking for renames because too many files changed (more than its rename limit, 1000):
    /// renamed files then show as deleted + added with all their lines. Worth a warning to the user.
    pub renames_skipped: bool,
}

const DIFF: &str = "diff";

impl Repo {
    /// The files changed from `from` (usually the [`merge_base`](Repo::merge_base)) to `HEAD`, with the counts
    /// of `git diff --numstat <from> HEAD` and renames detected.
    ///
    /// Every option user config could change is pinned here or in every command (see `PINNED_CONFIG`), and the
    /// result is sorted so `diff.orderFile` doesn't matter: the result is the same on every machine. The
    /// repository's own `.gitattributes` (in the working tree) and `.git/info/attributes` still apply: they can
    /// mark files binary. A path that isn't valid UTF-8 is an error rather than a changed name that points at no
    /// file.
    pub fn changed_files(&self, from: &Commit) -> Result<Diff, GitError> {
        let args = [
            DIFF,
            "--raw",
            "--numstat",
            "-z",
            "--find-renames",
            "-l1000",
            "--diff-algorithm=myers",
            "--ignore-submodules=none",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            from.id(),
            "HEAD",
            "--",
        ];
        let output = self.run(&args)?;
        if !output.status.success() {
            return Err(self.failed(&args, &output));
        }
        let unexpected = |detail| GitError::UnexpectedOutput {
            command: DIFF,
            detail,
        };
        let stdout = String::from_utf8(output.stdout)
            .map_err(|_| unexpected("a changed path is not valid UTF-8".to_owned()))?;
        let mut files = parse_raw_numstat(&stdout).map_err(unexpected)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Diff {
            files,
            renames_skipped: renames_skipped(&String::from_utf8_lossy(&output.stderr)),
        })
    }
}

/// Git's warning when rename detection hits the limit ends with "you may want to set your diff.renameLimit
/// variable to at least N"; the config name stays the same in every translation.
fn renames_skipped(stderr: &str) -> bool {
    stderr.contains("renameLimit")
}

/// Parses `git diff --raw --numstat -z`: NUL-separated fields, first one `--raw` record per file
/// (`:<old mode> <new mode> <ids> <status>`, then the path, or old and new path for a rename/copy), then one
/// `--numstat` record per file in the same order (`<added>\t<deleted>\t<path>`, or `<added>\t<deleted>\t`
/// followed by old and new path for a rename/copy; `-` instead of the counts for a binary file).
fn parse_raw_numstat(output: &str) -> Result<Vec<ChangedFile>, String> {
    let mut fields = output.split('\0').peekable();

    let mut entries = Vec::new();
    while let Some(raw) = fields.next_if(|field| field.starts_with(':')) {
        entries.push(parse_raw_record(raw, &mut fields)?);
    }

    let files = entries
        .into_iter()
        .map(|(path, kind, file_type)| {
            let (numstat_path, lines) = parse_numstat_record(&mut fields)?;
            if numstat_path != path {
                return Err(format!(
                    "numstat path `{numstat_path}` does not match raw path `{path}`"
                ));
            }
            Ok(ChangedFile {
                path,
                kind,
                file_type,
                lines,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    // `-z` ends the last record with a NUL, which leaves one empty field.
    match fields.find(|field| !field.is_empty()) {
        Some(extra) => Err(format!("unexpected field `{extra}` after the last record")),
        None => Ok(files),
    }
}

fn parse_raw_record<'a>(
    raw: &str,
    fields: &mut impl Iterator<Item = &'a str>,
) -> Result<(String, ChangeKind, FileType), String> {
    let malformed = || format!("malformed raw record `{raw}`");
    let mut parts = raw.trim_start_matches(':').split(' ');
    let (Some(old_mode), Some(new_mode), Some(_), Some(_), Some(status), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Err(malformed());
    };
    let letter = status.chars().next().ok_or_else(malformed)?;
    let mode = if letter == 'D' { old_mode } else { new_mode };
    let file_type = FileType::from_mode(mode);
    let path = next_path(fields)?;
    let (path, kind) = match letter {
        'A' => (path, ChangeKind::Added),
        'M' | 'T' => (path, ChangeKind::Modified),
        'D' => (path, ChangeKind::Deleted),
        'R' => (next_path(fields)?, ChangeKind::Renamed { from: path }),
        // Only with copy detection, which isn't asked for: the new file is an added file.
        'C' => (next_path(fields)?, ChangeKind::Added),
        other => return Err(format!("unknown status `{other}` in raw record `{raw}`")),
    };
    Ok((path, kind, file_type))
}

fn parse_numstat_record<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
) -> Result<(&'a str, Option<LineCounts>), String> {
    let record = fields
        .next()
        .ok_or("fewer numstat records than raw records")?;
    let mut parts = record.splitn(3, '\t');
    let (Some(added), Some(deleted), Some(path)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(format!("malformed numstat record `{record}`"));
    };
    let lines = match (added, deleted) {
        ("-", "-") => None,
        _ => Some(LineCounts {
            added: parse_count(added)?,
            deleted: parse_count(deleted)?,
        }),
    };
    let path = if path.is_empty() {
        // Rename or copy: old path, then new path.
        fields.next();
        next_field(fields)?
    } else {
        path
    };
    Ok((path, lines))
}

fn parse_count(count: &str) -> Result<usize, String> {
    count
        .parse()
        .map_err(|_| format!("`{count}` is not a line count"))
}

fn next_path<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Result<String, String> {
    next_field(fields).map(str::to_owned)
}

fn next_field<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Result<&'a str, String> {
    match fields.next() {
        Some(field) if !field.is_empty() => Ok(field),
        _ => Err("missing path".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(
        path: &str,
        kind: ChangeKind,
        file_type: FileType,
        lines: Option<(usize, usize)>,
    ) -> ChangedFile {
        ChangedFile {
            path: path.to_owned(),
            kind,
            file_type,
            lines: lines.map(|(added, deleted)| LineCounts { added, deleted }),
        }
    }

    #[test]
    fn parses_every_kind_of_change() {
        let output = concat!(
            ":100644 100644 bdc955b 8835708 M\0bin.dat\0",
            ":100644 000000 286c5f5 0000000 D\0del.txt\0",
            ":120000 000000 286c5f6 0000000 D\0link\0",
            ":100644 100644 0fdf397 f9d9a01 R085\0ren.txt\0renamed.txt\0",
            ":000000 100644 0000000 3e75765 A\0sp ace.txt\0",
            ":160000 160000 1111111 2222222 M\0sub\0",
            "-\t-\tbin.dat\0",
            "0\t1\tdel.txt\0",
            "0\t1\tlink\0",
            "1\t0\t\0ren.txt\0renamed.txt\0",
            "1\t0\tsp ace.txt\0",
            "1\t1\tsub\0",
        );
        assert_eq!(
            parse_raw_numstat(output),
            Ok(vec![
                file("bin.dat", ChangeKind::Modified, FileType::Regular, None),
                file(
                    "del.txt",
                    ChangeKind::Deleted,
                    FileType::Regular,
                    Some((0, 1))
                ),
                file("link", ChangeKind::Deleted, FileType::Symlink, Some((0, 1))),
                file(
                    "renamed.txt",
                    ChangeKind::Renamed {
                        from: "ren.txt".to_owned()
                    },
                    FileType::Regular,
                    Some((1, 0))
                ),
                file(
                    "sp ace.txt",
                    ChangeKind::Added,
                    FileType::Regular,
                    Some((1, 0))
                ),
                file(
                    "sub",
                    ChangeKind::Modified,
                    FileType::Submodule,
                    Some((1, 1))
                ),
            ])
        );
    }

    #[test]
    fn empty_diff_has_no_files() {
        assert_eq!(parse_raw_numstat(""), Ok(vec![]));
    }

    #[test]
    fn rejects_output_it_does_not_understand() {
        let cases: [&[&str]; 6] = [
            // no numstat record
            &[":100644 100644 a b M", "a.txt"],
            // not a count
            &[":100644 100644 a b M", "a.txt", "x\t1\ta.txt"],
            // numstat for another file
            &[":100644 100644 a b M", "a.txt", "1\t1\tb.txt"],
            // unknown status
            &[":100644 100644 a b U", "a.txt", "1\t1\ta.txt"],
            // missing modes
            &[":a b M", "a.txt", "1\t1\ta.txt"],
            // trailing field
            &[":100644 100644 a b M", "a.txt", "1\t1\ta.txt", "extra"],
        ];
        for fields in cases {
            let output = format!("{}\0", fields.join("\0"));
            assert!(parse_raw_numstat(&output).is_err(), "{fields:?}");
        }
    }

    #[test]
    fn recognises_the_rename_limit_warning() {
        let warning = "warning: exhaustive rename detection was skipped due to too many files.\n\
                       warning: you may want to set your diff.renameLimit variable to at least 3 and retry \
                       the command.\n";
        assert!(renames_skipped(warning));
        assert!(!renames_skipped(""));
        assert!(!renames_skipped("12:00:00.000 trace: built-in: git diff\n"));
    }
}

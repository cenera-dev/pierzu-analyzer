//! Real git repositories under Cargo's test temp directory, built from inline file contents and removed on drop.

use std::path::{Path, PathBuf};
use std::process::Command;

use pierzu_git::REPO_ENV_VARS;

pub struct TempRepo {
    path: PathBuf,
}

impl TempRepo {
    /// An empty repository on branch `main`.
    pub fn new(name: &str) -> Self {
        let path = fresh_dir(name);
        std::fs::create_dir_all(&path).unwrap();
        let repo = TempRepo { path };
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo
    }

    /// `git clone <args> <source> <new dir>`, for example a shallow or a bare clone.
    pub fn clone_from(source: &TempRepo, name: &str, args: &[&str]) -> Self {
        let path = fresh_dir(name);
        // `--depth` is ignored for plain local paths; a file:// URL makes git use the real transport.
        let source = source.path.display().to_string().replace('\\', "/");
        let url = if source.starts_with('/') {
            format!("file://{source}")
        } else {
            format!("file:///{source}")
        };
        let target = path.display().to_string();
        let mut clone_args = vec!["clone", "--quiet"];
        clone_args.extend_from_slice(args);
        clone_args.extend_from_slice(&[url.as_str(), target.as_str()]);
        git_in(Path::new(env!("CARGO_TARGET_TMPDIR")), &clone_args);
        TempRepo { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, path: &str, contents: impl AsRef<[u8]>) {
        let full = self.path.join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, contents).unwrap();
    }

    pub fn remove(&self, path: &str) {
        std::fs::remove_file(self.path.join(path)).unwrap();
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.commit_index(message);
    }

    /// Commits the index as it is, without staging the working tree.
    pub fn commit_index(&self, message: &str) {
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    /// Writes `path`'s contents as a blob and returns its ID, leaving the index alone.
    pub fn hash_blob(&self, path: &str) -> String {
        self.git(&["hash-object", "-w", "--", path])
    }

    /// Writes an index entry directly, so symlinks and gitlinks work on every platform.
    pub fn add_index_entry(&self, mode: &str, id: &str, path: &str) {
        let cacheinfo = format!("{mode},{id},{path}");
        self.git(&["update-index", "--add", "--cacheinfo", &cacheinfo]);
    }

    /// Runs git in the repository; panics if it fails, returns trimmed stdout.
    pub fn git(&self, args: &[&str]) -> String {
        git_in(&self.path, args)
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Test names are unique, so the name is enough; a crashed run's leftovers are removed first.
fn fresh_dir(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pierzu-git-{name}"));
    let _ = std::fs::remove_dir_all(&path);
    path
}

/// Runs git for test setup with a fixed identity and none of the developer's global or system config (hooks,
/// templates, signing, line-ending conversion).
fn git_in(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Pierzu Test",
            "-c",
            "user.email=test@pierzu.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-gitconfig"));
    for var in REPO_ENV_VARS {
        command.env_remove(var);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

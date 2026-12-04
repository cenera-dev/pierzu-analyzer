use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

const TIME_LIMIT: Duration = Duration::from_secs(60);
const PIPE_GRACE: Duration = Duration::from_secs(2);
const OUTPUT_LIMIT: usize = 512 * 1024 * 1024;
const LOCATION_VARIABLES: [&str; 11] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_ATTR_SOURCE",
    "GIT_SHALLOW_FILE",
];

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("cannot run git: {0}")]
    NotRun(std::io::Error),
    #[error("git {command} takes more than {} s", TIME_LIMIT.as_secs())]
    TimeLimit { command: String },
    #[error("git {command} failed: {message}")]
    Failed { command: String, message: String },
    #[error(
        "cannot compare with {0:?}: it names no commit of this repository; write HEAD, a branch, a tag or a full commit id (a short id does not work), with ~2 or ^1 for a parent"
    )]
    UnknownCommit(String),
    #[error("{0:?} has more than one meaning here; write a full name, such as refs/heads/main")]
    Ambiguous(String),
    #[error(
        "a shallow clone can have the wrong base: fetch all the history (git fetch --unshallow, or fetch-depth: 0 in CI)"
    )]
    Shallow,
    #[error("{0:?} and HEAD have no commit in common")]
    NoMergeBase(String),
    #[error("HEAD has no commit yet: commit first, then compare")]
    NoCommitYet,
    #[error("a path that is not UTF-8: {0}")]
    NotUtf8(String),
    #[error("{0:?} cannot be written on this system")]
    Path(String),
    #[error("temporary files: {0}")]
    TemporaryFiles(std::io::Error),
}

/// One run of Git: fixed arguments, no shell, a time limit. Git and its credential manager ask nothing; a
/// program that the user configured, such as SSH, still can. At the time limit Git is stopped, but not what it started.
pub(crate) struct Git {
    command: Command,
    name: String,
    input: Vec<u8>,
    limit: Duration,
}

impl Git {
    pub(crate) fn new(folder: &Path, name: &str) -> Self {
        Self::with(folder, None, name)
    }

    /// Git looks for no repository: the one it finds from `folder` can be another one.
    pub(crate) fn in_known_repository(repository: &Path, folder: &Path, name: &str) -> Self {
        Self::with(folder, Some(repository), name)
    }

    fn with(folder: &Path, repository: Option<&Path>, name: &str) -> Self {
        let mut command = Command::new("git");
        command.current_dir(folder);
        // A hook runs with variables that point Git at the repository and the index of the commit in progress.
        for variable in LOCATION_VARIABLES {
            command.env_remove(variable);
        }
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            .env("GIT_ASKPASS", "")
            .env("SSH_ASKPASS_REQUIRE", "never")
            // `git replace` and a grafts file change the files and the parents of a commit that exists.
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_GRAFT_FILE", "/dev/null")
            .args(["-c", "core.fsmonitor=false"])
            .args(["-c", "advice.graftFileDeprecated=false"]);
        if let Some(repository) = repository {
            let mut setting = OsString::from("--git-dir=");
            setting.push(repository);
            command.arg(setting);
        }
        command.arg(name);
        Self {
            command,
            name: name.to_owned(),
            input: Vec::new(),
            limit: TIME_LIMIT,
        }
    }

    pub(crate) fn args<S: AsRef<OsStr>>(mut self, args: impl IntoIterator<Item = S>) -> Self {
        self.command.args(args);
        self
    }

    pub(crate) fn input(mut self, input: Vec<u8>) -> Self {
        self.input = input;
        self
    }

    /// The whole output of a run that succeeds.
    pub(crate) fn output(self) -> Result<Vec<u8>, GitError> {
        self.run()?.succeeded()?.whole()
    }

    /// The output of a run that succeeds, when the caller sees by itself whether something is missing.
    pub(crate) fn output_so_far(self) -> Result<Vec<u8>, GitError> {
        Ok(self.run()?.succeeded()?.output.bytes)
    }

    /// The output of a run that succeeds, `None` when Git says no.
    pub(crate) fn answer(self) -> Result<Option<String>, GitError> {
        let finished = self.run()?;
        if finished.status.code() == Some(1) {
            return Ok(None);
        }
        let output = finished.succeeded()?.whole()?;
        Ok(Some(String::from_utf8_lossy(&output).trim_end().to_owned()))
    }

    fn run(mut self) -> Result<Finished, GitError> {
        let stdin = if self.input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        };
        let mut child = self
            .command
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(GitError::NotRun)?;
        if let Some(mut stdin) = child.stdin.take() {
            let input = self.input;
            // Git can stop before it reads everything; its exit status says so.
            thread::spawn(move || stdin.write_all(&input));
        }
        let output = child.stdout.take();
        let output = output.map(|pipe| read_in_background(pipe, OUTPUT_LIMIT));
        let message = child.stderr.take();
        let message = message.map(|pipe| read_in_background(pipe, OUTPUT_LIMIT));
        let late = || GitError::TimeLimit {
            command: self.name.clone(),
        };
        let deadline = Instant::now() + self.limit;
        let status = wait(&mut child, deadline)
            .map_err(GitError::NotRun)?
            .ok_or_else(late)?;
        // A program that Git started can keep a pipe open, and write to it, after Git ended.
        let pipes_end = Instant::now() + PIPE_GRACE;
        let unread = |error: std::io::Error| GitError::Failed {
            command: self.name.clone(),
            message: error.to_string(),
        };
        let output = received(output, pipes_end).map_err(unread)?;
        let message = received(message, pipes_end).map_err(unread)?;
        Ok(Finished {
            command: self.name,
            status,
            output,
            message: message.bytes,
        })
    }
}

struct Output {
    bytes: Vec<u8>,
    pipe_ended: bool,
}

struct Finished {
    command: String,
    status: ExitStatus,
    output: Output,
    message: Vec<u8>,
}

impl Finished {
    fn succeeded(self) -> Result<Self, GitError> {
        if self.status.success() {
            return Ok(self);
        }
        let message = String::from_utf8_lossy(&self.message).trim().to_owned();
        Err(GitError::Failed {
            command: self.command,
            message,
        })
    }

    fn whole(self) -> Result<Vec<u8>, GitError> {
        if self.output.pipe_ended {
            return Ok(self.output.bytes);
        }
        Err(GitError::Failed {
            command: self.command,
            message: "its output did not end".to_owned(),
        })
    }
}

struct Reading {
    bytes: Arc<Mutex<Vec<u8>>>,
    end: Receiver<std::io::Result<()>>,
}

fn read_in_background(mut pipe: impl Read + Send + 'static, limit: usize) -> Reading {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    // Nobody wants the rest when the other side is dropped, so the thread ends then.
    let shared = Arc::downgrade(&bytes);
    let (sender, end) = mpsc::channel();
    thread::spawn(move || sender.send(read_to_end(&mut pipe, &shared, limit)));
    Reading { bytes, end }
}

fn read_to_end(
    pipe: &mut impl Read,
    shared: &Weak<Mutex<Vec<u8>>>,
    limit: usize,
) -> std::io::Result<()> {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let length = match pipe.read(&mut buffer) {
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            length => length?,
        };
        let Some(bytes) = shared.upgrade().filter(|_| length > 0) else {
            return Ok(());
        };
        let mut bytes = bytes.lock().unwrap_or_else(PoisonError::into_inner);
        if bytes.len() + length > limit {
            return Err(std::io::Error::other(format!(
                "it writes more than {limit} bytes"
            )));
        }
        bytes.extend_from_slice(buffer.get(..length).unwrap_or_default());
    }
}

/// What was read until the pipe ended or `end` came.
fn received(reading: Option<Reading>, end: Instant) -> std::io::Result<Output> {
    let Some(reading) = reading else {
        return Ok(Output {
            bytes: Vec::new(),
            pipe_ended: true,
        });
    };
    let left = end.saturating_duration_since(Instant::now());
    let ended = reading.end.recv_timeout(left);
    let pipe_ended = ended.is_ok();
    ended.unwrap_or(Ok(()))?;
    let mut bytes = reading.bytes.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(Output {
        bytes: std::mem::take(&mut bytes),
        pipe_ended,
    })
}

/// `None` when the deadline comes first; the child is stopped then.
fn wait(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_past_its_deadline_is_stopped() {
        let mut waits_for_input = Git::new(Path::new("."), "hash-object")
            .args(["--stdin"])
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        assert!(
            wait(&mut waits_for_input, Instant::now())
                .unwrap()
                .is_none()
        );
        assert!(waits_for_input.try_wait().unwrap().is_some());
    }

    #[test]
    fn output_above_the_limit_is_an_error() {
        let read = |limit| {
            let reading = read_in_background([b'x'; 100].as_slice(), limit);
            received(Some(reading), Instant::now() + TIME_LIMIT)
        };
        assert_eq!(read(100).unwrap().bytes.len(), 100);
        assert!(read(99).is_err());
    }

    /// The program writes a little and ends by itself, so that this test is safe also when the code is wrong.
    #[test]
    fn a_program_that_outlives_git_and_keeps_writing_does_not_hold_it() {
        let start = Instant::now();
        let alias = "alias.leave=!for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; \
                     do echo more; sleep 1; done & echo done";
        let run = || Git::new(Path::new("."), "-c").args([alias, "leave"]);
        thread::scope(|runs| {
            let so_far = runs.spawn(|| run().output_so_far());
            let whole = runs.spawn(|| run().output());
            let answer = runs.spawn(|| run().answer());
            let output = so_far.join().unwrap().unwrap();
            assert!(String::from_utf8(output).unwrap().contains("done"));
            assert!(whole.join().unwrap().is_err(), "more could come");
            assert!(answer.join().unwrap().is_err(), "more could come");
        });
        assert!(start.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn a_failure_that_is_not_a_no_has_the_message_of_git() {
        let error = Git::new(Path::new("."), "hash-object")
            .args(["--no-such-option"])
            .answer()
            .unwrap_err();
        assert!(matches!(error, GitError::Failed { .. }), "{error}");
        assert!(error.to_string().contains("no-such-option"), "{error}");
    }

    #[test]
    fn a_run_has_the_time_limit() {
        let mut git = Git::new(Path::new("."), "version");
        assert_eq!(git.limit, TIME_LIMIT);
        git.limit = Duration::ZERO;
        let error = git.output().unwrap_err();
        assert!(matches!(error, GitError::TimeLimit { .. }), "{error}");
    }

    #[test]
    fn variables_of_a_hook_are_removed_and_those_of_the_user_are_kept() {
        let git = Git::new(Path::new("."), "version");
        let removed: Vec<_> = git
            .command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_owned())
            .collect();
        assert!(removed.contains(&"GIT_INDEX_FILE".into()));
        assert!(removed.contains(&"GIT_DIR".into()));
        assert!(removed.contains(&"GIT_ATTR_SOURCE".into()));
        assert!(removed.contains(&"GIT_SHALLOW_FILE".into()));
        assert!(!removed.contains(&"GIT_CONFIG_COUNT".into()));
    }

    #[test]
    fn the_guard_against_grafts_adds_no_advice_to_an_error() {
        let git = Git::new(Path::new("."), "version");
        let quiet = OsStr::new("advice.graftFileDeprecated=false");
        assert!(git.command.get_args().any(|argument| argument == quiet));
    }

    #[test]
    fn git_asks_nothing() {
        let git = Git::new(Path::new("."), "version");
        for (variable, value) in [
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GCM_INTERACTIVE", "never"),
            ("GIT_ASKPASS", ""),
            ("SSH_ASKPASS_REQUIRE", "never"),
        ] {
            let expected = (OsStr::new(variable), Some(OsStr::new(value)));
            assert!(git.command.get_envs().any(|set| set == expected));
        }
    }

    #[test]
    fn a_failure_has_the_message_of_git() {
        let error = Git::new(Path::new("."), "no-such-command")
            .output()
            .unwrap_err();
        assert!(error.to_string().contains("not a git command"), "{error}");
    }
}

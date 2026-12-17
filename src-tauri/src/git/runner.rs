//! Safe execution of the `git` executable.
//!
//! Security properties of every call:
//! - The program is always `git`. Arguments are passed as a vector and never go
//!   through a shell, so user input can never be interpreted as a command.
//! - stdin is closed unless input is provided explicitly: Git can never block on
//!   a prompt, and credential prompts are disabled (`GIT_TERMINAL_PROMPT=0`).
//! - Inherited `GIT_*` variables that could point Git at another repository,
//!   index or object store (or inject configuration) are removed. Only identity
//!   variables and `GIT_EXEC_PATH` are kept.
//! - Pathspec magic is disabled (`GIT_LITERAL_PATHSPECS=1`): a file named
//!   `:(exclude)*` is a file name, not a pattern.
//! - `core.fsmonitor`, which can execute a program on read-only commands, is
//!   disabled, and hooks never run (`core.hooksPath` points to the null
//!   device): a repository received from someone else may ship hooks.
//! - Diff commands must pass `--no-ext-diff --no-textconv`, and must compare
//!   the working tree with `diff-files` / `diff-index`, never `git diff`:
//!   `git diff` rewrites the index (and fires the `post-index-change` hook)
//!   even with `GIT_OPTIONAL_LOCKS=0`.
//! - Network access is disabled: every transport is refused before Git
//!   connects, promisor remotes are never fetched lazily, and credential
//!   helpers are cleared. A repository's own configuration cannot re-enable a
//!   transport because command-line settings take precedence.
//! - Filter drivers and transports declared by the repository itself are
//!   neutralized through [`Git::guarded`] (see `config_guard`). A repository
//!   whose own Git LFS settings would make the user's Git LFS run a command
//!   or write outside `.git/lfs/` is refused.
//! - Each call has a timeout and a cap on the size of its output. Every call,
//!   whether it ends normally or is stopped, kills whatever Git left running
//!   and reaps Git before returning (see `process`).
//! - Only the `git` module can build a command from a directory. Everywhere
//!   else, commands come from `OpenedRepository::git`, which always applies
//!   the guard.

use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::config_guard::ConfigGuard;
use super::process::Supervised;
use crate::error::{AppError, AppResult};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_MAX_STDOUT: usize = 16 * 1024 * 1024;
const MAX_STDERR: usize = 64 * 1024;
const READ_CHUNK: usize = 16 * 1024;

/// Hooks are looked up in the null device, where none can exist. An absolute
/// path, so a repository cannot ship a directory with that name.
const NO_HOOKS: &str = if cfg!(windows) {
    r"core.hooksPath=\\.\NUL"
} else {
    "core.hooksPath=/dev/null"
};

/// Options applied before every subcommand.
const GLOBAL_ARGS: &[&str] = &[
    "--no-pager",
    "-c",
    "core.quotePath=false",
    "-c",
    "color.ui=false",
    "-c",
    "core.fsmonitor=false",
    "-c",
    NO_HOOKS,
    // No transport is allowed. The per-protocol keys are set as well because
    // `protocol.<name>.allow` takes precedence over `protocol.allow`, and a
    // repository could otherwise re-enable one of them in its own config.
    "-c",
    "protocol.allow=never",
    "-c",
    "protocol.file.allow=never",
    "-c",
    "protocol.git.allow=never",
    "-c",
    "protocol.ssh.allow=never",
    "-c",
    "protocol.http.allow=never",
    "-c",
    "protocol.https.allow=never",
    "-c",
    "protocol.ext.allow=never",
    // An empty value resets the list of credential helpers.
    "-c",
    "credential.helper=",
];

/// Inherited `GIT_*` variables that are kept: author and committer identity,
/// and the location of Git's helpers (required by some Windows installations).
const ALLOWED_GIT_ENV: &[&str] = &[
    "GIT_AUTHOR_NAME",
    "GIT_AUTHOR_EMAIL",
    "GIT_COMMITTER_NAME",
    "GIT_COMMITTER_EMAIL",
    "GIT_EXEC_PATH",
];

/// Returns true for inherited environment variables that must not reach Git.
pub fn is_blocked_git_env(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("GIT_") && !ALLOWED_GIT_ENV.contains(&upper.as_str())
}

#[derive(Debug)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub success: bool,
}

impl GitOutput {
    /// Stdout as UTF-8 with the trailing line break removed.
    pub fn stdout_trimmed(&self) -> AppResult<String> {
        let text = std::str::from_utf8(&self.stdout).map_err(|_| {
            AppError::InvalidPath("Git returned text that is not valid UTF-8".into())
        })?;
        Ok(text.trim_end_matches(['\n', '\r']).to_owned())
    }
}

/// Builder for one `git` invocation in a given working directory.
#[derive(Debug)]
pub struct Git {
    cwd: PathBuf,
    /// `-c key=value` pairs that neutralize settings declared by the repository.
    overrides: Vec<OsString>,
    args: Vec<OsString>,
    stdin: Option<Vec<u8>>,
    timeout: Duration,
    max_stdout: usize,
    c_locale: bool,
}

impl Git {
    /// Private to the `git` module on purpose: everywhere else, commands are
    /// built by `OpenedRepository::git`, which always applies the guard.
    pub(in crate::git) fn new(cwd: impl Into<PathBuf>) -> Self {
        Self {
            cwd: cwd.into(),
            overrides: Vec::new(),
            args: Vec::new(),
            stdin: None,
            timeout: DEFAULT_TIMEOUT,
            max_stdout: DEFAULT_MAX_STDOUT,
            c_locale: true,
        }
    }

    /// Applies the neutralizations computed for this repository. Required for
    /// every command that can read or write file contents (status, diff, add…),
    /// because those commands run filter drivers.
    pub(in crate::git) fn guarded(mut self, guard: &ConfigGuard) -> Self {
        self.overrides.extend(guard.args().iter().cloned());
        self
    }

    pub fn arg(mut self, arg: impl AsRef<OsStr>) -> Self {
        self.args.push(arg.as_ref().to_owned());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args
            .extend(args.into_iter().map(|arg| arg.as_ref().to_owned()));
        self
    }

    /// Bytes written to Git's stdin (for example a commit message with `-F -`).
    pub fn stdin(mut self, input: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(input.into());
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn max_stdout(mut self, bytes: usize) -> Self {
        self.max_stdout = bytes;
        self
    }

    /// Keeps the user's locale. By default Git runs with `LC_ALL=C` so that its
    /// messages can be classified reliably; commands whose messages are shown
    /// to the user as they are may keep the user's locale instead.
    pub fn user_locale(mut self) -> Self {
        self.c_locale = false;
        self
    }

    /// Runs Git. A non-zero exit status is reported in the output, not as an error.
    pub fn output(self) -> AppResult<GitOutput> {
        let mut process =
            Supervised::spawn(&mut self.command()).map_err(|error| match error.kind() {
                ErrorKind::NotFound => AppError::GitNotFound,
                _ => AppError::Io(error),
            })?;
        let deadline = Instant::now() + self.timeout;
        let timeout_secs = self.timeout.as_secs().max(1);

        // Feed stdin from its own thread so a large input can never deadlock
        // against a full stdout pipe. Dropping the pipe sends EOF.
        if let (Some(input), Some(mut pipe)) = (self.stdin, process.child().stdin.take()) {
            thread::spawn(move || {
                let _ = pipe.write_all(&input);
            });
        }

        let child = process.child();
        let (Some(stdout_pipe), Some(stderr_pipe)) = (child.stdout.take(), child.stderr.take())
        else {
            process.terminate();
            return Err(AppError::Internal(
                "Git output pipes were not captured".into(),
            ));
        };
        let stdout_rx = spawn_reader(stdout_pipe, self.max_stdout, Overflow::Stop);
        let stderr_rx = spawn_reader(stderr_pipe, MAX_STDERR, Overflow::Discard);

        // Every early return below stops the whole process tree and reaps Git
        // first, so the caller can never start a command that overlaps this one.
        let stdout = match receive_until(&stdout_rx, deadline) {
            Some(Ok(captured)) if captured.overflowed => {
                process.terminate();
                return Err(AppError::OutputTooLarge(self.max_stdout));
            }
            Some(Ok(captured)) => captured.bytes,
            Some(Err(error)) => {
                process.terminate();
                return Err(AppError::Io(error));
            }
            None => {
                process.terminate();
                return Err(AppError::GitTimeout(timeout_secs));
            }
        };
        let stderr = match receive_until(&stderr_rx, deadline) {
            Some(Ok(captured)) => String::from_utf8_lossy(&captured.bytes).into_owned(),
            Some(Err(error)) => {
                process.terminate();
                return Err(AppError::Io(error));
            }
            None => {
                process.terminate();
                return Err(AppError::GitTimeout(timeout_secs));
            }
        };

        let status = wait_until(&mut process, deadline, timeout_secs)?;
        Ok(GitOutput {
            stdout,
            stderr,
            exit_code: status.code(),
            success: status.success(),
        })
    }

    /// Runs Git and turns a non-zero exit status into an error.
    pub fn run(self) -> AppResult<GitOutput> {
        let output = self.output()?;
        if output.success {
            Ok(output)
        } else {
            Err(classify_failure(&output.stderr))
        }
    }

    /// Every argument after `git`, in order, for tests that check how a
    /// command is built.
    #[cfg(test)]
    pub(crate) fn argv_for_tests(&self) -> Vec<String> {
        GLOBAL_ARGS
            .iter()
            .map(|arg| (*arg).to_owned())
            .chain(
                self.overrides
                    .iter()
                    .chain(&self.args)
                    .map(|arg| arg.to_string_lossy().into_owned()),
            )
            .collect()
    }

    fn command(&self) -> Command {
        let mut command = Command::new("git");
        command
            .current_dir(&self.cwd)
            .args(GLOBAL_ARGS)
            .args(&self.overrides)
            .args(&self.args)
            .stdin(if self.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        for (key, _) in std::env::vars_os() {
            if key.to_str().is_some_and(is_blocked_git_env) {
                command.env_remove(&key);
            }
        }
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env("GCM_INTERACTIVE", "never")
            // Never download missing objects of a partial clone (Git ≥ 2.44;
            // older versions are covered by the transport settings above).
            .env("GIT_NO_LAZY_FETCH", "1")
            // Transports with a "user" policy are refused as well.
            .env("GIT_PROTOCOL_FROM_USER", "0");
        if self.c_locale {
            command.env("LC_ALL", "C");
        }
        // Process creation flags (no console window on Windows, process group
        // or job) are set by `Supervised::spawn`.
        command
    }
}

/// Maps Git's stderr to a specific error. Relies on `LC_ALL=C` messages.
pub fn classify_failure(stderr: &str) -> AppError {
    let message = stderr.trim();
    let lower = message.to_ascii_lowercase();
    if lower.contains("dubious ownership") || lower.contains("unsafe repository") {
        AppError::UnsafeRepository(message.to_owned())
    } else if lower.contains("not a git repository") || lower.contains("must be run in a work tree")
    {
        AppError::NotARepository(message.to_owned())
    } else if lower.contains("promisor remote")
        || (lower.contains("transport '") && lower.contains("' not allowed"))
    {
        AppError::NetworkBlocked(message.to_owned())
    } else {
        AppError::GitFailed(message.to_owned())
    }
}

#[derive(Clone, Copy)]
enum Overflow {
    /// Stop reading: the closed pipe makes Git exit early.
    Stop,
    /// Keep draining but drop the excess, so Git never blocks on a full pipe.
    Discard,
}

struct Captured {
    bytes: Vec<u8>,
    overflowed: bool,
}

fn spawn_reader<R>(
    mut reader: R,
    limit: usize,
    overflow: Overflow,
) -> Receiver<std::io::Result<Captured>>
where
    R: Read + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut overflowed = false;
        let mut chunk = vec![0_u8; READ_CHUNK];
        let result = loop {
            match reader.read(&mut chunk) {
                Ok(0) => break Ok(Captured { bytes, overflowed }),
                Ok(read) => {
                    let room = limit.saturating_sub(bytes.len());
                    if read > room {
                        bytes.extend_from_slice(&chunk[..room]);
                        overflowed = true;
                        if let Overflow::Stop = overflow {
                            break Ok(Captured { bytes, overflowed });
                        }
                    } else {
                        bytes.extend_from_slice(&chunk[..read]);
                    }
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => break Err(error),
            }
        };
        let _ = sender.send(result);
    });
    receiver
}

fn receive_until<T>(receiver: &Receiver<T>, deadline: Instant) -> Option<T> {
    receiver
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .ok()
}

fn wait_until(
    process: &mut Supervised,
    deadline: Instant,
    timeout_secs: u64,
) -> AppResult<ExitStatus> {
    loop {
        match process.try_wait() {
            // Ended, what it left behind killed, and reaped: the process tree
            // must not be signalled any more.
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {}
            Err(error) => {
                process.terminate();
                return Err(AppError::Io(error));
            }
        }
        if Instant::now() >= deadline {
            process.terminate();
            return Err(AppError::GitTimeout(timeout_secs));
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("temporary directory")
    }

    #[test]
    fn runs_git() {
        let dir = temp_dir();
        let output = Git::new(dir.path()).arg("--version").run().unwrap();
        assert!(output.stdout_trimmed().unwrap().starts_with("git version"));
    }

    #[test]
    fn reports_non_zero_exit_without_failing() {
        let dir = temp_dir();
        let output = Git::new(dir.path())
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .unwrap();
        assert!(!output.success);
        assert_eq!(output.exit_code, Some(128));
    }

    #[test]
    fn run_classifies_failures() {
        let dir = temp_dir();
        let error = Git::new(dir.path())
            .args(["rev-parse", "--show-toplevel"])
            .run()
            .unwrap_err();
        assert_eq!(error.code(), "not_a_repository");
    }

    #[test]
    fn writes_stdin() {
        let dir = temp_dir();
        let output = Git::new(dir.path())
            .args(["hash-object", "--stdin"])
            .stdin("hello\n")
            .run()
            .unwrap();
        assert_eq!(
            output.stdout_trimmed().unwrap(),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn closes_stdin_when_no_input_is_given() {
        // Without input, stdin must be EOF immediately instead of waiting forever.
        let dir = temp_dir();
        let output = Git::new(dir.path())
            .args(["hash-object", "--stdin"])
            .timeout(Duration::from_secs(5))
            .run()
            .unwrap();
        assert_eq!(
            output.stdout_trimmed().unwrap(),
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
        );
    }

    #[test]
    fn caps_stdout() {
        let dir = temp_dir();
        let error = Git::new(dir.path())
            .args(["help", "-a"])
            .max_stdout(64)
            .output()
            .unwrap_err();
        assert_eq!(error.code(), "output_too_large");
    }

    #[cfg(unix)]
    #[test]
    fn enforces_the_timeout() {
        let dir = temp_dir();
        let started = Instant::now();
        let error = Git::new(dir.path())
            .args(["-c", "alias.slow=!sleep 5", "slow"])
            .timeout(Duration::from_millis(300))
            .output()
            .unwrap_err();
        assert_eq!(error.code(), "git_timeout");
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    /// A stopped call must stop what Git started too: here a shell that keeps
    /// appending to a file. Runs on every platform (process group on Unix,
    /// job object on Windows, where `git` may itself be a launcher).
    #[test]
    fn timeout_stops_every_process_git_started() {
        let dir = temp_dir();
        Git::new(dir.path()).args(["init", "-q"]).run().unwrap();
        let heartbeat = dir.path().join("heartbeat.log");
        let size = || std::fs::metadata(&heartbeat).map_or(0, |meta| meta.len());

        // `!` aliases run from the top of the working tree: the relative
        // file name lands in `dir`.
        let error = Git::new(dir.path())
            .args([
                "-c",
                "alias.beat=!while :; do echo x >> heartbeat.log; done",
                "beat",
            ])
            .timeout(Duration::from_secs(1))
            .output()
            .unwrap_err();
        assert_eq!(error.code(), "git_timeout");
        assert!(size() > 0, "the shell never started");

        // Once the call has returned, nothing writes to the file any more.
        thread::sleep(Duration::from_millis(300));
        let stopped = size();
        thread::sleep(Duration::from_millis(1500));
        assert_eq!(size(), stopped, "a process started by Git is still running");
    }

    /// A process that Git starts in the background must not outlive a call
    /// that ends normally: here a shell loop, detached from Git's output, that
    /// keeps appending to a file after Git has exited successfully.
    #[test]
    fn a_normal_exit_stops_every_process_git_left_behind() {
        let dir = temp_dir();
        Git::new(dir.path()).args(["init", "-q"]).run().unwrap();
        let heartbeat = dir.path().join("background.log");
        let size = || std::fs::metadata(&heartbeat).map_or(0, |meta| meta.len());

        let started = Instant::now();
        let output = Git::new(dir.path())
            .args([
                "-c",
                "alias.spawn=!(while :; do echo x >> background.log; sleep 0.01; done) \
                 </dev/null >/dev/null 2>&1 & sleep 0.5",
                "spawn",
            ])
            .timeout(Duration::from_secs(20))
            .run()
            .unwrap();
        assert!(output.success);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "not a normal exit"
        );
        assert!(size() > 0, "the background loop never started");

        thread::sleep(Duration::from_millis(300));
        let stopped = size();
        thread::sleep(Duration::from_millis(1500));
        assert_eq!(size(), stopped, "a process left by Git is still running");
    }

    #[test]
    fn treats_pathspec_magic_literally() {
        let dir = temp_dir();
        Git::new(dir.path()).args(["init", "-q"]).run().unwrap();
        std::fs::write(dir.path().join("kept.txt"), "x").unwrap();
        // With magic pathspecs this would match every file except kept.txt.
        let output = Git::new(dir.path())
            .args(["ls-files", "--others", "--", ":(exclude)kept.txt"])
            .run()
            .unwrap();
        assert_eq!(output.stdout_trimmed().unwrap(), "");
    }

    #[test]
    fn blocks_repository_redirection_variables() {
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_COUNT",
            "GIT_EXTERNAL_DIFF",
            "git_dir",
        ] {
            assert!(is_blocked_git_env(name), "{name} should be blocked");
        }
        for name in ["GIT_AUTHOR_NAME", "GIT_COMMITTER_EMAIL", "PATH", "HOME"] {
            assert!(!is_blocked_git_env(name), "{name} should be kept");
        }
    }

    #[test]
    fn classifies_messages() {
        assert_eq!(
            classify_failure("fatal: detected dubious ownership in repository at '/x'").code(),
            "unsafe_repository"
        );
        assert_eq!(
            classify_failure(
                "fatal: not a git repository (or any of the parent directories): .git"
            )
            .code(),
            "not_a_repository"
        );
        assert_eq!(
            classify_failure("fatal: could not fetch 5626abf from promisor remote").code(),
            "network_blocked"
        );
        assert_eq!(
            classify_failure("fatal: transport 'https' not allowed").code(),
            "network_blocked"
        );
        assert_eq!(classify_failure("error: boom").code(), "git_failed");
    }

    #[test]
    fn refuses_every_transport_before_connecting() {
        // Port 9 (discard) on the loopback interface: even if the protection
        // failed, the attempt would stay on this machine.
        let dir = temp_dir();
        for url in [
            "https://127.0.0.1:9/repo.git",
            "http://127.0.0.1:9/repo.git",
            "ssh://127.0.0.1:9/repo.git",
            "git://127.0.0.1:9/repo.git",
            "file:///nonexistent/repo.git",
            "ext::git-remote-never",
        ] {
            let error = Git::new(dir.path())
                .args(["ls-remote", url])
                .timeout(Duration::from_secs(10))
                .run()
                .unwrap_err();
            assert_eq!(error.code(), "network_blocked", "{url}: {error}");
        }
    }

    #[test]
    fn clears_credential_helpers() {
        let dir = temp_dir();
        let output = Git::new(dir.path())
            .args(["config", "--get-all", "credential.helper"])
            .output()
            .unwrap();
        // Command-line values come last: the final empty value resets the list,
        // whatever helpers the machine's own configuration declares.
        let values = String::from_utf8(output.stdout).unwrap();
        assert_eq!(values.lines().last(), Some(""), "{values:?}");
    }
}

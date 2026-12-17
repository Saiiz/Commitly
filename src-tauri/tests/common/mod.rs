//! Helpers that build real Git repositories in temporary directories.
//! Setup commands run Git directly, isolated from the user's global and system
//! configuration, so tests never depend on the machine they run on.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

pub struct TempRepo {
    _dir: tempfile::TempDir,
    pub root: PathBuf,
}

impl TempRepo {
    /// `git init` with the given initial branch. No commit is created.
    pub fn init(branch: &str) -> Self {
        Self::init_in("repo", branch)
    }

    /// Same as [`TempRepo::init`] with a custom directory name.
    pub fn init_in(name: &str, branch: &str) -> Self {
        let dir = tempfile::tempdir().expect("temporary directory");
        let root = dunce::canonicalize(dir.path()).unwrap().join(name);
        std::fs::create_dir_all(&root).unwrap();
        let repo = Self { _dir: dir, root };
        repo.git(&["init", "-q", "-b", branch]);
        repo
    }

    pub fn path_str(&self) -> &str {
        self.root.to_str().expect("UTF-8 temp path")
    }

    pub fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    pub fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    /// Runs a setup Git command and returns its trimmed stdout.
    pub fn git(&self, args: &[&str]) -> String {
        run_git(&self.root, args)
    }

    /// Runs a setup Git command that is expected to fail (for example a merge
    /// that stops on a conflict). Returns whether it succeeded.
    pub fn git_may_fail(&self, args: &[&str]) -> bool {
        setup_command(&self.root, args)
            .output()
            .expect("git is installed")
            .status
            .success()
    }

    /// Changes the modification time of a file without touching its content.
    /// Git then has to read the content again to know whether it changed.
    pub fn touch_mtime(&self, relative: &str) {
        let file = std::fs::File::options()
            .write(true)
            .open(self.root.join(relative))
            .unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000))
            .unwrap();
    }

    /// Path of a marker file next to the repository (outside the working tree).
    pub fn marker(&self, name: &str) -> PathBuf {
        self.root.parent().unwrap().join(name)
    }
}

pub fn run_git(cwd: &Path, args: &[&str]) -> String {
    let output = setup_command(cwd, args).output().expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Plain Git, without any of Commitly's protections, isolated from the
/// machine's configuration. Used for setup and for control assertions.
pub fn setup_command(cwd: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(cwd)
        .args([
            "-c",
            "user.name=Commitly Tests",
            "-c",
            "user.email=tests@commitly.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgsign=false",
            // No automatic maintenance: recent Git runs it in the background
            // after a commit, and it would still be writing to `.git` while
            // a test checks that a read writes nothing.
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", null_device())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    command
}

/// A shell command that appends a line to `marker`. Git runs filter drivers,
/// `core.sshCommand` and credential helpers through a POSIX shell on every
/// platform (Git for Windows ships its own `sh`), so this works everywhere.
pub fn marker_command(marker: &Path) -> String {
    let path = marker.to_str().unwrap().replace('\\', "/");
    format!("echo ran >> '{path}'")
}

/// `file://` URL of a local directory, on every platform.
pub fn file_url(path: &Path) -> String {
    let path = path.to_str().unwrap().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

/// Every file under `root` (`.git` included) with its content (or link target)
/// and its modification time, and every directory. Two equal snapshots mean
/// nothing was written, not even a rewrite with identical content, and no
/// file or directory was created or removed. Symbolic links are not followed.
pub fn snapshot(root: &Path) -> BTreeMap<PathBuf, (Vec<u8>, Option<SystemTime>)> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            let modified = metadata.modified().ok();
            if metadata.is_dir() {
                // Presence only: a directory's own time changes whenever an
                // entry is added or removed, which the file list shows anyway.
                files.insert(path.clone(), (Vec::new(), None));
                pending.push(path);
            } else if metadata.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                let target = target.to_string_lossy().as_bytes().to_vec();
                files.insert(path, (target, modified));
            } else {
                let content = std::fs::read(&path).unwrap();
                files.insert(path, (content, modified));
            }
        }
    }
    files
}

fn null_device() -> &'static str {
    if cfg!(windows) {
        "NUL"
    } else {
        "/dev/null"
    }
}

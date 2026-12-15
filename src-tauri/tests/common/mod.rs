//! Helpers that build real Git repositories in temporary directories.
//! Setup commands run Git directly, isolated from the user's global and system
//! configuration, so tests never depend on the machine they run on.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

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
}

pub fn run_git(cwd: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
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
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", null_device())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn null_device() -> &'static str {
    if cfg!(windows) {
        "NUL"
    } else {
        "/dev/null"
    }
}

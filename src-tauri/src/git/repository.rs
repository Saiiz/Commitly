//! Repository detection: root, name, the state of HEAD and operations in
//! progress.
//!
//! Opening a repository is read-only: it runs `git --version`, `git rev-parse`,
//! `git symbolic-ref` and `git config`, and checks which files exist in the Git
//! directory. None of these commands reads file contents or writes anything.
//! They are the only commands that run before the configuration guard exists
//! (it is built from `git config`); every later command carries the guard.

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::config_guard::ConfigGuard;
use super::paths;
use super::runner::{classify_failure, Git};
use super::version;
use crate::error::{AppError, AppResult};

/// Largest `.git` file accepted (a `gitdir:` pointer is one short line).
const GITFILE_LIMIT: u64 = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryInfo {
    /// Canonical absolute path of the working tree root.
    pub root: String,
    /// Name of the root directory.
    pub name: String,
    pub head: HeadState,
    /// Operations started outside Commitly and not finished yet.
    pub operations: Vec<RepositoryOperation>,
    /// Filter drivers declared by the repository itself and disabled by
    /// Commitly. File contents are then shown as stored on disk.
    pub disabled_filters: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HeadState {
    /// HEAD points to a branch that has commits.
    Branch { name: String },
    /// HEAD points to a branch without any commit yet (fresh `git init`).
    /// This is a normal state, not an error.
    Unborn { name: String },
    /// HEAD points directly to a commit.
    Detached { commit: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RepositoryOperation {
    Merge,
    Rebase,
    /// `git am`, which also uses the `rebase-apply` directory.
    ApplyMailbox,
    CherryPick,
    Revert,
    Bisect,
}

/// A repository that passed every check, with what later commands need.
///
/// Only [`open_repository`] can build one (the fields are private), and
/// [`OpenedRepository::git`] is the only way to run Git outside the `git`
/// module: every such command carries the repository's guard.
#[derive(Debug, Clone)]
pub struct OpenedRepository {
    root: PathBuf,
    git_dir: PathBuf,
    guard: ConfigGuard,
    info: RepositoryInfo,
}

impl OpenedRepository {
    /// A Git command for this repository: run from its root, with the guard
    /// (neutralized filters and transports) and every runner protection.
    pub fn git(&self) -> Git {
        Git::new(&self.root).guarded(&self.guard)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }

    /// Overrides applied to every command built by [`OpenedRepository::git`].
    pub fn guard(&self) -> &ConfigGuard {
        &self.guard
    }

    pub fn info(&self) -> &RepositoryInfo {
        &self.info
    }

    pub fn into_info(self) -> RepositoryInfo {
        self.info
    }
}

/// Opens the repository containing `path`. Any directory inside a working tree
/// resolves to the root of that working tree.
pub fn open(path: &str) -> AppResult<RepositoryInfo> {
    open_repository(path).map(OpenedRepository::into_info)
}

/// Same as [`open`], keeping the Git directory and the configuration guard.
pub fn open_repository(path: &str) -> AppResult<OpenedRepository> {
    let directory = paths::canonical_directory(path)?;
    version::ensure_supported(&directory)?;

    let bare = Git::new(&directory)
        .args(["rev-parse", "--is-bare-repository"])
        .run()?;
    if bare.stdout_trimmed()? == "true" {
        return Err(AppError::BareRepository);
    }

    let toplevel = Git::new(&directory)
        .args(["rev-parse", "--show-toplevel"])
        .run()?
        .stdout_trimmed()?;
    let root = dunce::canonicalize(&toplevel)?;
    let git_dir = Git::new(&directory)
        .args(["rev-parse", "--absolute-git-dir"])
        .run()?
        .stdout_trimmed()?;
    let git_dir = dunce::canonicalize(&git_dir)?;
    ensure_worktree_owns_git_dir(&directory, &root, &git_dir)?;

    // Fails closed: without a guard, nothing that reads file contents may run.
    let guard = ConfigGuard::scan(&root)?;

    let root_text = root
        .to_str()
        .ok_or_else(|| AppError::InvalidPath("the repository path is not valid UTF-8".into()))?
        .to_owned();
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&root_text)
        .to_owned();

    let info = RepositoryInfo {
        head: read_head(&root, &guard)?,
        operations: read_operations(&git_dir),
        disabled_filters: guard.neutralized_filters().map(str::to_owned).collect(),
        root: root_text,
        name,
    };
    Ok(OpenedRepository {
        root,
        git_dir,
        guard,
        info,
    })
}

/// The working tree must be the directory that holds the repository's `.git`,
/// and the selected folder must be inside it.
///
/// `core.worktree` can point a repository at any directory on the disk: a
/// folder received from someone else could make Git list and read the user's
/// home directory. Linked worktrees and submodules are accepted: their `.git`
/// is a file whose `gitdir:` line leads to the same Git directory.
fn ensure_worktree_owns_git_dir(selected: &Path, root: &Path, git_dir: &Path) -> AppResult<()> {
    let owns = declared_git_dir(root)?
        .and_then(|declared| dunce::canonicalize(declared).ok())
        .is_some_and(|declared| declared == git_dir);
    if owns && selected.starts_with(root) {
        return Ok(());
    }
    Err(AppError::WorktreeOutsideRepository(format!(
        "Git uses {} as the working tree of {}",
        root.display(),
        git_dir.display()
    )))
}

/// The Git directory designated by `<root>/.git`: the directory itself, or
/// the target of a `gitdir:` file. `None` when there is no usable `.git`.
fn declared_git_dir(root: &Path) -> AppResult<Option<PathBuf>> {
    let dot_git = root.join(".git");
    let metadata = match fs::metadata(&dot_git) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if metadata.is_dir() {
        return Ok(Some(dot_git));
    }
    if !metadata.is_file() {
        return Ok(None);
    }

    let mut bytes = Vec::new();
    fs::File::open(&dot_git)?
        .take(GITFILE_LIMIT)
        .read_to_end(&mut bytes)?;
    let Ok(content) = String::from_utf8(bytes) else {
        return Ok(None);
    };
    let Some(target) = content
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("gitdir: "))
        .map(str::trim_end)
        .filter(|target| !target.is_empty())
    else {
        return Ok(None);
    };
    let target = Path::new(target);
    Ok(Some(if target.is_absolute() {
        target.to_path_buf()
    } else {
        root.join(target)
    }))
}

fn read_head(root: &Path, guard: &ConfigGuard) -> AppResult<HeadState> {
    let symbolic = Git::new(root)
        .guarded(guard)
        .args(["symbolic-ref", "--quiet", "--short", "HEAD"])
        .output()?;

    if symbolic.success {
        let name = symbolic.stdout_trimmed()?;
        let has_commits = Git::new(root)
            .guarded(guard)
            .args(["rev-parse", "--quiet", "--verify", "HEAD^{commit}"])
            .output()?
            .success;
        return Ok(if has_commits {
            HeadState::Branch { name }
        } else {
            HeadState::Unborn { name }
        });
    }

    // `symbolic-ref --quiet` exits with 1 when HEAD is detached.
    if symbolic.exit_code != Some(1) {
        return Err(classify_failure(&symbolic.stderr));
    }
    let commit = Git::new(root)
        .guarded(guard)
        .args(["rev-parse", "--short", "HEAD"])
        .run()?
        .stdout_trimmed()?;
    Ok(HeadState::Detached { commit })
}

/// Operations in progress, detected from the files Git keeps in the Git
/// directory of this working tree (linked worktrees have their own).
fn read_operations(git_dir: &Path) -> Vec<RepositoryOperation> {
    let exists = |name: &str| fs::symlink_metadata(git_dir.join(name)).is_ok();
    let mut operations = Vec::new();
    if exists("rebase-merge") {
        operations.push(RepositoryOperation::Rebase);
    } else if exists("rebase-apply") {
        operations.push(if exists("rebase-apply/applying") {
            RepositoryOperation::ApplyMailbox
        } else {
            RepositoryOperation::Rebase
        });
    }
    for (file, operation) in [
        ("MERGE_HEAD", RepositoryOperation::Merge),
        ("CHERRY_PICK_HEAD", RepositoryOperation::CherryPick),
        ("REVERT_HEAD", RepositoryOperation::Revert),
        ("BISECT_LOG", RepositoryOperation::Bisect),
    ] {
        if exists(file) {
            operations.push(operation);
        }
    }
    operations
}

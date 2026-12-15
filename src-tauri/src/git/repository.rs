//! Repository detection: root, name and the state of HEAD.

use std::path::Path;

use serde::Serialize;

use super::paths;
use super::runner::{classify_failure, Git};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryInfo {
    /// Canonical absolute path of the working tree root.
    pub root: String,
    /// Name of the root directory.
    pub name: String,
    pub head: HeadState,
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

/// Opens the repository containing `path`. Any directory inside a working tree
/// resolves to the root of that working tree.
pub fn open(path: &str) -> AppResult<RepositoryInfo> {
    let directory = paths::canonical_directory(path)?;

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
    let root_text = root
        .to_str()
        .ok_or_else(|| AppError::InvalidPath("the repository path is not valid UTF-8".into()))?
        .to_owned();
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&root_text)
        .to_owned();

    Ok(RepositoryInfo {
        head: read_head(&root)?,
        root: root_text,
        name,
    })
}

fn read_head(root: &Path) -> AppResult<HeadState> {
    let symbolic = Git::new(root)
        .args(["symbolic-ref", "--quiet", "--short", "HEAD"])
        .output()?;

    if symbolic.success {
        let name = symbolic.stdout_trimmed()?;
        let has_commits = Git::new(root)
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
        .args(["rev-parse", "--short", "HEAD"])
        .run()?
        .stdout_trimmed()?;
    Ok(HeadState::Detached { commit })
}

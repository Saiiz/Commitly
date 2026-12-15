//! Path validation. Every path received from the frontend goes through here
//! before it reaches the file system or Git.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Validates a directory chosen by the user and returns its canonical form
/// (absolute, symbolic links resolved, no `\\?\` prefix on Windows).
pub fn canonical_directory(input: &str) -> AppResult<PathBuf> {
    if input.trim().is_empty() {
        return Err(AppError::InvalidPath("the path is empty".into()));
    }
    if input.contains('\0') {
        return Err(AppError::InvalidPath("the path contains a NUL byte".into()));
    }
    let path = Path::new(input);
    if !path.is_absolute() {
        return Err(AppError::InvalidPath("the path must be absolute".into()));
    }
    let canonical = dunce::canonicalize(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => AppError::PathNotFound,
        _ => AppError::Io(error),
    })?;
    if !canonical.is_dir() {
        return Err(AppError::NotADirectory);
    }
    Ok(canonical)
}

/// Resolves a repository-relative path (as reported by Git) and guarantees it
/// stays inside `root`, which must be canonical.
///
/// Rejected: absolute paths, `..`, drive prefixes, NUL bytes, anything inside
/// `.git`, and parent directories that resolve outside the repository through
/// symbolic links. The last component is intentionally NOT resolved: Git
/// tracks a symbolic link itself, so callers must inspect it with
/// `symlink_metadata` and never follow it.
pub fn resolve_in_repository(root: &Path, relative: &str) -> AppResult<PathBuf> {
    if relative.is_empty() {
        return Err(AppError::InvalidPath("the path is empty".into()));
    }
    if relative.contains('\0') {
        return Err(AppError::InvalidPath("the path contains a NUL byte".into()));
    }
    #[cfg(windows)]
    if relative.contains(':') {
        return Err(AppError::InvalidPath(format!("{relative} contains ':'")));
    }

    let mut clean = PathBuf::new();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) if is_git_dir(part) => {
                return Err(AppError::InvalidPath(format!(
                    "{relative} points inside the .git directory"
                )));
            }
            Component::Normal(part) => clean.push(part),
            _ => {
                return Err(AppError::InvalidPath(format!(
                    "{relative} is not a path inside the repository"
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(AppError::InvalidPath("the path is empty".into()));
    }

    let joined = root.join(&clean);
    ensure_parent_inside(root, &joined)?;
    Ok(joined)
}

/// Checks that the deepest existing ancestor of `path` resolves inside `root`.
fn ensure_parent_inside(root: &Path, path: &Path) -> AppResult<()> {
    let mut ancestor = path.parent();
    while let Some(dir) = ancestor {
        match std::fs::symlink_metadata(dir) {
            Ok(_) => {
                let resolved = dunce::canonicalize(dir).map_err(|_| {
                    AppError::InvalidPath(format!("{} cannot be resolved", dir.display()))
                })?;
                return if resolved.starts_with(root) {
                    Ok(())
                } else {
                    Err(AppError::InvalidPath(
                        "the path resolves outside the repository".into(),
                    ))
                };
            }
            Err(error) if error.kind() == ErrorKind::NotFound => ancestor = dir.parent(),
            Err(error) => return Err(AppError::Io(error)),
        }
    }
    Err(AppError::InvalidPath(
        "the path has no existing parent".into(),
    ))
}

fn is_git_dir(part: &OsStr) -> bool {
    part.to_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(".git"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap().join("repo");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        Fixture { _dir: dir, root }
    }

    #[test]
    fn accepts_nested_and_missing_paths() {
        let fx = fixture();
        assert_eq!(
            resolve_in_repository(&fx.root, "src/main.rs").unwrap(),
            fx.root.join("src/main.rs")
        );
        // Deleted files no longer exist on disk but are still valid targets.
        assert_eq!(
            resolve_in_repository(&fx.root, "gone/deeply/old.txt").unwrap(),
            fx.root.join("gone/deeply/old.txt")
        );
        assert!(resolve_in_repository(&fx.root, "docs/été ✓.md").is_ok());
    }

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        let fx = fixture();
        for input in [
            "",
            "../outside.txt",
            "src/../../outside.txt",
            "..",
            "/etc/passwd",
            "src/\0evil",
            ".git/config",
            "sub/.GIT/hooks/pre-commit",
        ] {
            assert!(
                resolve_in_repository(&fx.root, input).is_err(),
                "{input:?} must be rejected"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_parent_symlinks_that_escape() {
        let fx = fixture();
        let outside = fx.root.parent().unwrap().join("outside");
        fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, fx.root.join("escape")).unwrap();
        assert_eq!(
            resolve_in_repository(&fx.root, "escape/secret.txt")
                .unwrap_err()
                .code(),
            "invalid_path"
        );
    }

    #[cfg(unix)]
    #[test]
    fn keeps_a_final_symlink_unresolved() {
        let fx = fixture();
        std::os::unix::fs::symlink("/etc/passwd", fx.root.join("link")).unwrap();
        // The link itself lives in the repository; it is returned as-is.
        assert_eq!(
            resolve_in_repository(&fx.root, "link").unwrap(),
            fx.root.join("link")
        );
    }

    #[test]
    fn validates_selected_directories() {
        let fx = fixture();
        assert_eq!(
            canonical_directory(fx.root.to_str().unwrap()).unwrap(),
            fx.root
        );
        assert_eq!(canonical_directory("").unwrap_err().code(), "invalid_path");
        assert_eq!(
            canonical_directory("relative/dir").unwrap_err().code(),
            "invalid_path"
        );
        assert_eq!(
            canonical_directory(fx.root.join("missing").to_str().unwrap())
                .unwrap_err()
                .code(),
            "path_not_found"
        );
        assert_eq!(
            canonical_directory(fx.root.join("src/main.rs").to_str().unwrap())
                .unwrap_err()
                .code(),
            "not_a_directory"
        );
    }
}

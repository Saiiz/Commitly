//! Minimum Git version check.
//!
//! 2.26 is the first version with `git config --show-scope`, which the
//! configuration guard needs to tell the user's settings from the repository's.
//! Running without that guard is not an option, so older versions are refused.

use std::path::Path;

use super::runner::Git;
use crate::error::{AppError, AppResult};

pub const MINIMUM: (u32, u32) = (2, 26);

/// Fails with `git_version_unsupported` when the installed Git is too old or
/// its version cannot be read.
pub fn ensure_supported(cwd: &Path) -> AppResult<()> {
    let output = Git::new(cwd).arg("--version").run()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let text = text.trim();
    match parse(text) {
        Some(version) if version >= MINIMUM => Ok(()),
        _ => Err(AppError::GitVersionUnsupported(format!(
            "{text} (Git {}.{} or later is required)",
            MINIMUM.0, MINIMUM.1
        ))),
    }
}

/// Reads major and minor from `git version 2.43.0`, `git version 2.39.3 (Apple
/// Git-146)` or `git version 2.45.1.windows.1`.
pub fn parse(text: &str) -> Option<(u32, u32)> {
    let number = text
        .strip_prefix("git version ")?
        .split_whitespace()
        .next()?;
    let mut parts = number.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_formats() {
        assert_eq!(parse("git version 2.43.0"), Some((2, 43)));
        assert_eq!(parse("git version 2.39.3 (Apple Git-146)"), Some((2, 39)));
        assert_eq!(parse("git version 2.45.1.windows.1"), Some((2, 45)));
        assert_eq!(parse("git version 3.0.0"), Some((3, 0)));
    }

    #[test]
    fn rejects_unknown_formats() {
        for text in [
            "",
            "git version",
            "git version x.y",
            "hub version 2.43.0",
            "2.43.0",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn compares_versions() {
        assert!(parse("git version 2.25.1").unwrap() < MINIMUM);
        assert!(parse("git version 2.26.0").unwrap() >= MINIMUM);
        assert!(parse("git version 3.1.0").unwrap() >= MINIMUM);
    }

    #[test]
    fn accepts_the_installed_git() {
        let dir = tempfile::tempdir().unwrap();
        ensure_supported(dir.path()).unwrap();
    }
}

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// Every error the backend can return to the frontend.
///
/// Serialized as `{ "code": "<snake_case>", "message": "<technical detail>" }`:
/// the UI translates `code` and only shows `message` as optional detail.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("path does not exist")]
    PathNotFound,
    #[error("path is not a directory")]
    NotADirectory,
    #[error("not a Git repository: {0}")]
    NotARepository(String),
    #[error("bare repositories have no working tree")]
    BareRepository,
    #[error("Git refused the repository: {0}")]
    UnsafeRepository(String),
    #[error("the working tree is configured outside the repository: {0}")]
    WorktreeOutsideRepository(String),
    #[error("the repository configuration cannot be neutralized safely: {0}")]
    UnsafeConfiguration(String),
    #[error("Git executable not found")]
    GitNotFound,
    #[error("unsupported Git version: {0}")]
    GitVersionUnsupported(String),
    #[error("network access is disabled: {0}")]
    NetworkBlocked(String),
    #[error("the repository is no longer available: {0}")]
    RepositoryUnavailable(String),
    #[error("no repository is open")]
    NoRepositoryOpen,
    #[error("Git did not finish within {0} seconds")]
    GitTimeout(u64),
    #[error("Git failed: {0}")]
    GitFailed(String),
    #[error("Git output exceeded {0} bytes")]
    OutputTooLarge(usize),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidPath(_) => "invalid_path",
            AppError::PathNotFound => "path_not_found",
            AppError::NotADirectory => "not_a_directory",
            AppError::NotARepository(_) => "not_a_repository",
            AppError::BareRepository => "bare_repository",
            AppError::UnsafeRepository(_) => "unsafe_repository",
            AppError::WorktreeOutsideRepository(_) => "worktree_outside_repository",
            AppError::UnsafeConfiguration(_) => "unsafe_configuration",
            AppError::GitNotFound => "git_not_found",
            AppError::GitVersionUnsupported(_) => "git_version_unsupported",
            AppError::NetworkBlocked(_) => "network_blocked",
            AppError::RepositoryUnavailable(_) => "repository_unavailable",
            AppError::NoRepositoryOpen => "no_repository_open",
            AppError::GitTimeout(_) => "git_timeout",
            AppError::GitFailed(_) => "git_failed",
            AppError::OutputTooLarge(_) => "output_too_large",
            AppError::Io(_) => "io",
            AppError::Internal(_) => "internal",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_code_and_message() {
        let json = serde_json::to_value(AppError::NotARepository("/tmp".into())).unwrap();
        assert_eq!(json["code"], "not_a_repository");
        assert_eq!(json["message"], "not a Git repository: /tmp");
    }

    #[test]
    fn codes_are_unique_snake_case() {
        let errors = [
            AppError::InvalidPath(String::new()),
            AppError::PathNotFound,
            AppError::NotADirectory,
            AppError::NotARepository(String::new()),
            AppError::BareRepository,
            AppError::UnsafeRepository(String::new()),
            AppError::WorktreeOutsideRepository(String::new()),
            AppError::UnsafeConfiguration(String::new()),
            AppError::GitNotFound,
            AppError::GitVersionUnsupported(String::new()),
            AppError::NetworkBlocked(String::new()),
            AppError::RepositoryUnavailable(String::new()),
            AppError::NoRepositoryOpen,
            AppError::GitTimeout(1),
            AppError::GitFailed(String::new()),
            AppError::OutputTooLarge(1),
            AppError::Io(std::io::Error::other("x")),
            AppError::Internal(String::new()),
        ];
        let mut codes: Vec<&str> = errors.iter().map(AppError::code).collect();
        assert!(codes
            .iter()
            .all(|code| code.chars().all(|c| c.is_ascii_lowercase() || c == '_')));
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), errors.len());
    }
}

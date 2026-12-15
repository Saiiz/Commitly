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
    #[error("Git executable not found")]
    GitNotFound,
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
            AppError::GitNotFound => "git_not_found",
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
}

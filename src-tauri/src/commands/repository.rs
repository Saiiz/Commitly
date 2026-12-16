use super::run_blocking;
use crate::error::AppResult;
use crate::git::repository::{self, RepositoryInfo};

/// Opens the Git repository that contains `path`.
/// The path is validated and canonicalized before Git sees it.
#[tauri::command]
pub async fn open_repository(path: String) -> AppResult<RepositoryInfo> {
    run_blocking(move || repository::open(&path)).await
}

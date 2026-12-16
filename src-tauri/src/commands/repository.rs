use tauri::State;

use super::run_blocking;
use crate::error::AppResult;
use crate::git::repository::RepositoryInfo;
use crate::session::SharedSession;

/// Opens the Git repository that contains `path` and makes it the current one.
/// The path is validated and canonicalized before Git sees it.
#[tauri::command]
pub async fn open_repository(
    path: String,
    session: State<'_, SharedSession>,
) -> AppResult<RepositoryInfo> {
    let session = session.inner().clone();
    run_blocking(move || session.open(&path)).await
}

/// Checks the current repository again. Takes no path: it can only refresh
/// the repository that `open_repository` validated.
#[tauri::command]
pub async fn refresh_repository(session: State<'_, SharedSession>) -> AppResult<RepositoryInfo> {
    let session = session.inner().clone();
    run_blocking(move || session.refresh()).await
}

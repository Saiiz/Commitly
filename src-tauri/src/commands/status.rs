use tauri::State;

use super::run_blocking;
use crate::error::AppResult;
use crate::git::status::StatusSnapshot;
use crate::session::SharedSession;

/// Revalidates the current repository and reads its changes. Takes no path:
/// it can only read the repository that `open_repository` validated.
/// Nothing in the repository is written, except what Git LFS may write under
/// `.git/lfs/` and its `lfs.repositoryformatversion` key (see `git::status`,
/// also for the disk space those files take).
#[tauri::command]
pub async fn read_status(session: State<'_, SharedSession>) -> AppResult<StatusSnapshot> {
    let session = session.inner().clone();
    run_blocking(move || session.read_status()).await
}

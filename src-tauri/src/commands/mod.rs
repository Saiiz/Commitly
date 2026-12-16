//! Tauri commands: a thin layer that runs blocking Git work off the main thread.

pub mod repository;
pub mod status;

use crate::error::{AppError, AppResult};

/// Runs blocking work on Tauri's thread pool so the window stays responsive.
pub(crate) async fn run_blocking<T, F>(work: F) -> AppResult<T>
where
    F: FnOnce() -> AppResult<T> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

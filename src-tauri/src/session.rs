//! The repository currently open in the window.
//!
//! Only `open_repository` takes a path from the interface. Every later command
//! works on the repository validated here, so the interface can never point
//! Git at another directory.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::error::{AppError, AppResult};
use crate::git::repository::{self, OpenedRepository, RepositoryInfo};
use crate::git::status::{self, StatusLimits, StatusSnapshot};

pub type SharedSession = Arc<RepositorySession>;

#[derive(Debug, Default)]
pub struct RepositorySession {
    state: Mutex<State>,
    /// Held for the whole of a status read.
    reads: Mutex<()>,
}

#[derive(Debug, Default)]
struct State {
    /// Incremented by every `open`, so a slow request that was superseded
    /// never replaces the repository opened after it.
    generation: u64,
    current: Option<OpenedRepository>,
}

impl RepositorySession {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the repository containing `path` and makes it current. On failure
    /// the previously open repository stays open.
    pub fn open(&self, path: &str) -> AppResult<RepositoryInfo> {
        let generation = {
            let mut state = self.lock();
            state.generation += 1;
            state.generation
        };
        let opened = repository::open_repository(path)?;
        let info = opened.info().clone();
        self.store_if_current(generation, Some(opened));
        Ok(info)
    }

    /// Checks the current repository again: HEAD, operations in progress and
    /// every safety check, with its configuration read anew. A repository
    /// that was moved, deleted or became unsafe is closed.
    pub fn revalidate(&self) -> AppResult<OpenedRepository> {
        self.revalidate_current().map(|(_, opened)| opened)
    }

    /// Reads the changes of the current repository, after revalidating it.
    ///
    /// The guard computed by that revalidation applies to every command of the
    /// read. A setting added to the repository's configuration while the read
    /// runs (usually well under a second; longer only when commands run up to
    /// their timeouts) is not seen by this read: the next read revalidates
    /// again and refuses or neutralizes it before running anything else.
    pub fn read_status(&self) -> AppResult<StatusSnapshot> {
        self.read_status_with(&StatusLimits::default())
    }

    /// [`Self::read_status`] with explicit limits (used by tests).
    pub fn read_status_with(&self, limits: &StatusLimits) -> AppResult<StatusSnapshot> {
        // One read at a time: two status commands never run together.
        let _reading = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        let (generation, opened) = self.revalidate_current()?;
        match status::read(&opened, limits) {
            Ok(status) => Ok(StatusSnapshot {
                repository: opened.into_info(),
                status,
            }),
            Err(error) => {
                // The repository can disappear between the checks and the
                // read: report it as such, not as a Git failure.
                let error = match error {
                    AppError::NotARepository(_)
                    | AppError::PathNotFound
                    | AppError::NotADirectory => unavailable(opened.root()),
                    _ if !opened.root().is_dir() => unavailable(opened.root()),
                    error => error,
                };
                if closes_repository(&error) {
                    self.store_if_current(generation, None);
                }
                Err(error)
            }
        }
    }

    fn revalidate_current(&self) -> AppResult<(u64, OpenedRepository)> {
        let (generation, root) = {
            let state = self.lock();
            let root = state
                .current
                .as_ref()
                .map(|current| current.root().to_path_buf())
                .ok_or(AppError::NoRepositoryOpen)?;
            (state.generation, root)
        };
        match reopen(&root) {
            Ok(opened) => {
                self.store_if_current(generation, Some(opened.clone()));
                Ok((generation, opened))
            }
            Err(error) => {
                if closes_repository(&error) {
                    self.store_if_current(generation, None);
                }
                Err(error)
            }
        }
    }

    /// The repository later commands must work on.
    pub fn current(&self) -> AppResult<OpenedRepository> {
        self.lock()
            .current
            .clone()
            .ok_or(AppError::NoRepositoryOpen)
    }

    fn store_if_current(&self, generation: u64, value: Option<OpenedRepository>) {
        let mut state = self.lock();
        if state.generation == generation {
            state.current = value;
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // The state stays consistent even if a holder panicked: every update
        // is a single assignment.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Errors after which the repository must not stay open.
pub fn closes_repository(error: &AppError) -> bool {
    matches!(
        error,
        AppError::RepositoryUnavailable(_)
            | AppError::WorktreeOutsideRepository(_)
            | AppError::UnsafeConfiguration(_)
            | AppError::UnsafeRepository(_)
    )
}

/// Opens `root` again and checks that it is still the root of the same
/// working tree.
fn reopen(root: &Path) -> AppResult<OpenedRepository> {
    let path = root.to_str().ok_or_else(|| unavailable(root))?;
    match repository::open_repository(path) {
        Ok(opened) if opened.root() == root => Ok(opened),
        // The folder still exists but now belongs to another repository
        // (for example its own `.git` was deleted inside a parent repository).
        Ok(_) => Err(unavailable(root)),
        Err(AppError::PathNotFound | AppError::NotADirectory | AppError::NotARepository(_)) => {
            Err(unavailable(root))
        }
        Err(error) => Err(error),
    }
}

fn unavailable(root: &Path) -> AppError {
    AppError::RepositoryUnavailable(root.display().to_string())
}

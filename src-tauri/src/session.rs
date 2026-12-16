//! The repository currently open in the window.
//!
//! Only `open_repository` takes a path from the interface. Every later command
//! works on the repository validated here, so the interface can never point
//! Git at another directory.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::error::{AppError, AppResult};
use crate::git::repository::{self, OpenedRepository, RepositoryInfo};

pub type SharedSession = Arc<RepositorySession>;

#[derive(Debug, Default)]
pub struct RepositorySession {
    state: Mutex<State>,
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
        let info = opened.info.clone();
        self.store_if_current(generation, Some(opened));
        Ok(info)
    }

    /// Checks the current repository again: HEAD, operations in progress and
    /// every safety check. A repository that was moved, deleted or became
    /// unsafe is closed.
    pub fn refresh(&self) -> AppResult<RepositoryInfo> {
        let (generation, root) = {
            let state = self.lock();
            let root = state
                .current
                .as_ref()
                .map(|current| current.root.clone())
                .ok_or(AppError::NoRepositoryOpen)?;
            (state.generation, root)
        };
        match reopen(&root) {
            Ok(opened) => {
                let info = opened.info.clone();
                self.store_if_current(generation, Some(opened));
                Ok(info)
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
    let unavailable = || AppError::RepositoryUnavailable(root.display().to_string());
    let path = root.to_str().ok_or_else(unavailable)?;
    match repository::open_repository(path) {
        Ok(opened) if opened.root == root => Ok(opened),
        // The folder still exists but now belongs to another repository
        // (for example its own `.git` was deleted inside a parent repository).
        Ok(_) => Err(unavailable()),
        Err(AppError::PathNotFound | AppError::NotADirectory | AppError::NotARepository(_)) => {
            Err(unavailable())
        }
        Err(error) => Err(error),
    }
}

//! Git integration. All Git access goes through [`runner::Git`].

pub mod config_guard;
pub mod paths;
mod porcelain;
mod process;
pub mod repo_path;
pub mod repository;
pub mod runner;
pub mod status;
pub mod version;

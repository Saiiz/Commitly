//! Commitly desktop backend.
//!
//! The frontend can only reach the commands registered in [`run`]. There is no
//! generic "run git" command and no shell plugin: each command validates its
//! input and calls Git through [`git::runner::Git`].

pub mod commands;
pub mod error;
pub mod git;
pub mod session;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(session::SharedSession::default())
        .invoke_handler(tauri::generate_handler![
            commands::repository::open_repository,
            commands::repository::refresh_repository,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Commitly");
}

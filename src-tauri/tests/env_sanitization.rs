//! Runs in its own test binary (own process) because it changes the
//! environment, which would race with tests running in parallel threads.

mod common;

use commitly_lib::git::repository::{open, open_repository, HeadState};
use common::TempRepo;

#[test]
fn inherited_git_variables_cannot_redirect_git() {
    let target = TempRepo::init("main");
    let decoy = TempRepo::init("decoy-branch");

    // Simulates launching Commitly from a shell that exported these variables.
    std::env::set_var("GIT_DIR", decoy.root.join(".git"));
    std::env::set_var("GIT_WORK_TREE", &decoy.root);
    std::env::set_var("GIT_INDEX_FILE", decoy.root.join("bogus-index"));

    let info = open(target.path_str()).unwrap();
    assert_eq!(info.root, target.path_str());
    assert_eq!(
        info.head,
        HeadState::Unborn {
            name: "main".into()
        }
    );

    let git_dir = open_repository(target.path_str())
        .unwrap()
        .git()
        .args(["rev-parse", "--git-dir"])
        .run()
        .unwrap()
        .stdout_trimmed()
        .unwrap();
    assert_eq!(git_dir, ".git");
}

//! `open_repository` against real temporary repositories.

mod common;

use commitly_lib::git::repository::{open, HeadState};
use common::{run_git, TempRepo};

#[test]
fn opens_a_repository_with_commits() {
    let repo = TempRepo::init("main");
    repo.write("README.md", "# Demo\n");
    repo.commit_all("docs: add readme");

    let info = open(repo.path_str()).unwrap();
    assert_eq!(info.root, repo.path_str());
    assert_eq!(info.name, "repo");
    assert_eq!(
        info.head,
        HeadState::Branch {
            name: "main".into()
        }
    );
}

#[test]
fn a_repository_without_commits_is_not_an_error() {
    let repo = TempRepo::init("main");
    repo.write("draft.txt", "not committed yet\n");

    let info = open(repo.path_str()).unwrap();
    assert_eq!(
        info.head,
        HeadState::Unborn {
            name: "main".into()
        }
    );
}

#[test]
fn reports_the_unborn_branch_name() {
    let repo = TempRepo::init("trunk");
    assert_eq!(
        open(repo.path_str()).unwrap().head,
        HeadState::Unborn {
            name: "trunk".into()
        }
    );
}

#[test]
fn a_subdirectory_resolves_to_the_repository_root() {
    let repo = TempRepo::init("main");
    repo.write("src/app/main.rs", "fn main() {}\n");
    repo.commit_all("feat: init");

    let info = open(repo.root.join("src/app").to_str().unwrap()).unwrap();
    assert_eq!(info.root, repo.path_str());
}

#[test]
fn detects_a_detached_head() {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "1\n");
    repo.commit_all("first");
    repo.write("a.txt", "2\n");
    repo.commit_all("second");
    let first = repo.git(&["rev-parse", "--short", "HEAD~1"]);
    repo.git(&["checkout", "-q", "--detach", "HEAD~1"]);

    assert_eq!(
        open(repo.path_str()).unwrap().head,
        HeadState::Detached { commit: first }
    );
}

#[test]
fn keeps_unicode_and_slashes_in_branch_and_directory_names() {
    let repo = TempRepo::init_in("projet été", "feature/émoji-✓");
    let info = open(repo.path_str()).unwrap();
    assert_eq!(info.name, "projet été");
    assert_eq!(
        info.head,
        HeadState::Unborn {
            name: "feature/émoji-✓".into()
        }
    );
}

#[test]
fn rejects_a_plain_directory() {
    let dir = tempfile::tempdir().unwrap();
    let error = open(dir.path().to_str().unwrap()).unwrap_err();
    assert_eq!(error.code(), "not_a_repository");
}

#[test]
fn rejects_the_git_directory_itself() {
    let repo = TempRepo::init("main");
    let error = open(repo.root.join(".git").to_str().unwrap()).unwrap_err();
    assert_eq!(error.code(), "not_a_repository");
}

#[test]
fn rejects_a_bare_repository() {
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("bare.git");
    std::fs::create_dir(&bare).unwrap();
    run_git(&bare, &["init", "-q", "--bare"]);

    let error = open(bare.to_str().unwrap()).unwrap_err();
    assert_eq!(error.code(), "bare_repository");
}

#[test]
fn rejects_invalid_paths() {
    let repo = TempRepo::init("main");
    repo.write("file.txt", "x");

    assert_eq!(open("").unwrap_err().code(), "invalid_path");
    assert_eq!(open("relative/path").unwrap_err().code(), "invalid_path");
    assert_eq!(
        open(repo.root.join("missing").to_str().unwrap())
            .unwrap_err()
            .code(),
        "path_not_found"
    );
    assert_eq!(
        open(repo.root.join("file.txt").to_str().unwrap())
            .unwrap_err()
            .code(),
        "not_a_directory"
    );
}

#[test]
fn a_path_that_looks_like_an_option_is_just_a_path() {
    let dir = tempfile::tempdir().unwrap();
    let tricky = dir.path().join("--upload-pack=touch pwned");
    std::fs::create_dir(&tricky).unwrap();
    run_git(&tricky, &["init", "-q", "-b", "main"]);

    let info = open(tricky.to_str().unwrap()).unwrap();
    assert_eq!(info.name, "--upload-pack=touch pwned");
    assert!(!dir.path().join("pwned").exists());
}

/// A repository copied from an untrusted source can carry a `.git/config`
/// whose `core.fsmonitor` runs an arbitrary program on `git status`.
#[cfg(unix)]
#[test]
fn never_runs_a_malicious_fsmonitor_hook_from_repository_config() {
    use commitly_lib::git::runner::Git;

    let repo = TempRepo::init("main");
    let marker = repo.root.parent().unwrap().join("fsmonitor-ran");
    repo.git(&[
        "config",
        "core.fsmonitor",
        &format!("touch '{}'", marker.display()),
    ]);
    repo.write("a.txt", "1\n");

    // Control: plain Git does run the hook, so this test can detect a regression.
    repo.git(&["status", "--porcelain"]);
    assert!(marker.exists(), "control: plain git status runs the hook");
    std::fs::remove_file(&marker).unwrap();

    open(repo.path_str()).unwrap();
    Git::new(&repo.root)
        .args(["status", "--porcelain=v2", "-z"])
        .run()
        .unwrap();
    assert!(
        !marker.exists(),
        "core.fsmonitor must never run through Commitly"
    );
}

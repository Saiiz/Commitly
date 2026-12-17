//! `open_repository` against real temporary repositories.

mod common;

use commitly_lib::git::repository::{open, HeadState, RepositoryOperation};
use common::{file_url, run_git, TempRepo};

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
    use commitly_lib::session::RepositorySession;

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

    // The status read the interface uses: status plus both count commands.
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();
    session.read_status().unwrap();
    assert!(
        !marker.exists(),
        "core.fsmonitor must never run through Commitly"
    );
}

#[test]
fn rejects_a_worktree_configured_outside_the_folder() {
    let repo = TempRepo::init("main");
    let outside = repo.marker("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), "not part of the repository\n").unwrap();
    repo.git(&["config", "core.worktree", outside.to_str().unwrap()]);

    let error = open(repo.path_str()).unwrap_err();
    assert_eq!(error.code(), "worktree_outside_repository", "{error}");
}

#[test]
fn rejects_a_worktree_redirected_to_a_parent_folder() {
    // The folder received from someone else sits inside the user's files, and
    // its configuration claims that parent folder as the working tree.
    let home = TempRepo::init("unused");
    let parent = home.marker("home");
    let evil = parent.join("Downloads").join("evil");
    std::fs::create_dir_all(&evil).unwrap();
    run_git(&evil, &["init", "-q", "-b", "main"]);
    run_git(
        &evil,
        &["config", "core.worktree", parent.to_str().unwrap()],
    );

    let error = open(evil.to_str().unwrap()).unwrap_err();
    assert_eq!(error.code(), "worktree_outside_repository", "{error}");
}

#[test]
fn opens_a_linked_worktree() {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "1\n");
    repo.commit_all("init");
    let linked = repo.marker("linked");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "feature",
        linked.to_str().unwrap(),
    ]);

    let info = open(linked.to_str().unwrap()).unwrap();
    assert_eq!(info.root, linked.to_str().unwrap());
    assert_eq!(
        info.head,
        HeadState::Branch {
            name: "feature".into()
        }
    );
}

#[test]
fn opens_a_submodule() {
    // Git sets `core.worktree` in a submodule's Git directory: this is the
    // legitimate case the worktree check must keep accepting.
    let library = TempRepo::init_in("library", "main");
    library.write("lib.txt", "1\n");
    library.commit_all("init");
    let app = TempRepo::init_in("app", "main");
    app.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        &file_url(&library.root),
        "vendor/library",
    ]);
    app.commit_all("add submodule");
    let submodule = app.root.join("vendor").join("library");

    let info = open(submodule.to_str().unwrap()).unwrap();
    assert_eq!(
        info.root,
        dunce::canonicalize(&submodule).unwrap().to_str().unwrap()
    );
    let info = open(app.path_str()).unwrap();
    assert_eq!(info.root, app.path_str());
}

/// `main` and `other` both change the same line of `a.txt`.
fn repo_with_conflicting_branches() -> TempRepo {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "base\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("a.txt", "other\n");
    repo.commit_all("other");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("a.txt", "main\n");
    repo.commit_all("main");
    repo
}

#[test]
fn reports_no_operation_in_a_quiet_repository() {
    let repo = repo_with_conflicting_branches();
    assert!(open(repo.path_str()).unwrap().operations.is_empty());
}

#[test]
fn detects_a_merge_in_progress() {
    let repo = repo_with_conflicting_branches();
    assert!(!repo.git_may_fail(&["merge", "-q", "other"]));
    assert_eq!(
        open(repo.path_str()).unwrap().operations,
        [RepositoryOperation::Merge]
    );
}

#[test]
fn detects_a_rebase_in_progress() {
    let repo = repo_with_conflicting_branches();
    assert!(!repo.git_may_fail(&["rebase", "-q", "other"]));
    let info = open(repo.path_str()).unwrap();
    assert_eq!(info.operations, [RepositoryOperation::Rebase]);
    // A stopped rebase detaches HEAD; this is still a normal state.
    assert!(matches!(info.head, HeadState::Detached { .. }));
}

#[test]
fn detects_a_cherry_pick_in_progress() {
    let repo = repo_with_conflicting_branches();
    assert!(!repo.git_may_fail(&["cherry-pick", "other"]));
    assert_eq!(
        open(repo.path_str()).unwrap().operations,
        [RepositoryOperation::CherryPick]
    );
}

#[test]
fn detects_a_revert_in_progress() {
    let repo = repo_with_conflicting_branches();
    repo.write("a.txt", "later\n");
    repo.commit_all("later");
    assert!(!repo.git_may_fail(&["revert", "--no-edit", "HEAD~1"]));
    assert_eq!(
        open(repo.path_str()).unwrap().operations,
        [RepositoryOperation::Revert]
    );
}

#[test]
fn detects_a_bisect_in_progress() {
    let repo = repo_with_conflicting_branches();
    repo.git(&["bisect", "start"]);
    assert_eq!(
        open(repo.path_str()).unwrap().operations,
        [RepositoryOperation::Bisect]
    );
}

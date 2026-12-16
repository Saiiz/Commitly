//! The window's repository session: only the repository validated by `open`
//! is ever used, and a repository that disappears or becomes unsafe is closed.

mod common;

use commitly_lib::git::repository::HeadState;
use commitly_lib::session::RepositorySession;
use common::TempRepo;

fn committed_repo() -> TempRepo {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "1\n");
    repo.commit_all("init");
    repo
}

fn current_root(session: &RepositorySession) -> String {
    session
        .current()
        .unwrap()
        .root()
        .to_str()
        .unwrap()
        .to_owned()
}

#[test]
fn revalidating_without_an_open_repository_is_refused() {
    let session = RepositorySession::new();
    assert_eq!(
        session.revalidate().unwrap_err().code(),
        "no_repository_open"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn revalidating_reads_the_repository_again() {
    let repo = TempRepo::init("main");
    let session = RepositorySession::new();
    let info = session.open(repo.path_str()).unwrap();
    assert_eq!(
        info.head,
        HeadState::Unborn {
            name: "main".into()
        }
    );

    repo.write("a.txt", "1\n");
    repo.commit_all("init");
    let info = session.revalidate().unwrap().into_info();
    assert_eq!(
        info.head,
        HeadState::Branch {
            name: "main".into()
        }
    );
}

#[test]
fn opening_from_a_subfolder_keeps_the_root() {
    let repo = committed_repo();
    repo.write("src/deep/file.txt", "x\n");
    let session = RepositorySession::new();
    session
        .open(repo.root.join("src").join("deep").to_str().unwrap())
        .unwrap();
    assert_eq!(current_root(&session), repo.path_str());
    assert_eq!(
        session.revalidate().unwrap().into_info().root,
        repo.path_str()
    );
}

#[test]
fn a_failed_open_keeps_the_previous_repository() {
    let repo = committed_repo();
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();

    let missing = repo.marker("missing");
    assert_eq!(
        session.open(missing.to_str().unwrap()).unwrap_err().code(),
        "path_not_found"
    );
    let not_a_repository = repo.marker("plain");
    std::fs::create_dir_all(&not_a_repository).unwrap();
    assert_eq!(
        session
            .open(not_a_repository.to_str().unwrap())
            .unwrap_err()
            .code(),
        "not_a_repository"
    );

    assert_eq!(current_root(&session), repo.path_str());
}

#[test]
fn opening_another_repository_replaces_the_current_one() {
    let first = committed_repo();
    let second = committed_repo();
    let session = RepositorySession::new();
    session.open(first.path_str()).unwrap();
    session.open(second.path_str()).unwrap();
    assert_eq!(current_root(&session), second.path_str());
    assert_eq!(
        session.revalidate().unwrap().into_info().root,
        second.path_str()
    );
}

#[test]
fn a_deleted_repository_is_closed() {
    let repo = committed_repo();
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();

    std::fs::remove_dir_all(&repo.root).unwrap();
    assert_eq!(
        session.revalidate().unwrap_err().code(),
        "repository_unavailable"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn a_folder_that_falls_back_to_a_parent_repository_is_closed() {
    // Revalidation must never silently move from the opened repository to the
    // repository that contains it.
    let parent = committed_repo();
    let child = parent.root.join("child");
    std::fs::create_dir_all(&child).unwrap();
    common::run_git(&child, &["init", "-q", "-b", "main"]);
    let session = RepositorySession::new();
    session.open(child.to_str().unwrap()).unwrap();

    std::fs::remove_dir_all(child.join(".git")).unwrap();
    assert_eq!(
        session.revalidate().unwrap_err().code(),
        "repository_unavailable"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn a_repository_whose_worktree_moves_outside_is_closed() {
    let repo = committed_repo();
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();

    let outside = repo.marker("outside");
    std::fs::create_dir_all(&outside).unwrap();
    repo.git(&["config", "core.worktree", outside.to_str().unwrap()]);
    assert_eq!(
        session.revalidate().unwrap_err().code(),
        "worktree_outside_repository"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn a_repository_that_gains_an_unsafe_filter_is_closed() {
    let repo = committed_repo();
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();

    repo.git(&["config", "filter.a=b.clean", "anything"]);
    assert_eq!(
        session.revalidate().unwrap_err().code(),
        "unsafe_configuration"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn the_current_repository_carries_its_configuration_guard() {
    let repo = committed_repo();
    repo.git(&["config", "filter.evil.clean", "anything"]);
    let session = RepositorySession::new();
    let info = session.open(repo.path_str()).unwrap();
    assert_eq!(info.disabled_filters, ["evil"]);

    let current = session.current().unwrap();
    assert_eq!(
        current.guard().neutralized_filters().collect::<Vec<_>>(),
        ["evil"]
    );

    // A filter added later is picked up by the next revalidation.
    repo.git(&["config", "filter.other.smudge", "anything"]);
    assert_eq!(
        session.revalidate().unwrap().into_info().disabled_filters,
        ["evil", "other"]
    );
    let current = session.current().unwrap();
    assert_eq!(
        current.guard().neutralized_filters().collect::<Vec<_>>(),
        ["evil", "other"]
    );
}

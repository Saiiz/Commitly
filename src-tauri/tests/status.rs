//! `read_status` against real temporary repositories: what is listed, how,
//! and that reading never writes anything.

mod common;

use std::path::Path;

use commitly_lib::git::repository::RepositoryOperation;
use commitly_lib::git::status::{
    ChangeEntry, ChangeType, ConflictType, EntryKind, FileType, LineStats, RepositoryStatus,
    StatusLimits, SubmoduleState,
};
use commitly_lib::session::RepositorySession;
use common::{file_url, run_git, snapshot, TempRepo};

/// Everything under `root`, minus `.git/lfs/`, where Git LFS may write during
/// a read when the machine registers it (decision D1, checked in
/// `git_lfs.rs`). These repositories have no LFS file: `.git/config` must not
/// change.
fn read_only_snapshot(root: &Path) -> impl PartialEq + std::fmt::Debug {
    let lfs = root.join(".git").join("lfs");
    let mut files = snapshot(root);
    files.retain(|path, _| !path.starts_with(&lfs));
    files
}

/// Opens the repository at `root` and reads its status, checking that
/// nothing was written.
fn read_at(root: &Path, limits: &StatusLimits) -> RepositoryStatus {
    let before = read_only_snapshot(root);
    let session = RepositorySession::new();
    session.open(root.to_str().unwrap()).unwrap();
    let snapshot = session.read_status_with(limits).unwrap();
    assert_eq!(snapshot.repository.root, root.to_str().unwrap());
    assert_eq!(
        read_only_snapshot(root),
        before,
        "reading the status wrote to the repository"
    );
    snapshot.status
}

fn read_with(repo: &TempRepo, limits: &StatusLimits) -> RepositoryStatus {
    read_at(&repo.root, limits)
}

fn read(repo: &TempRepo) -> RepositoryStatus {
    read_with(repo, &StatusLimits::default())
}

fn entry<'a>(status: &'a RepositoryStatus, path: &str, kind: EntryKind) -> &'a ChangeEntry {
    status
        .entries
        .iter()
        .find(|entry| entry.path == path && entry.kind == kind)
        .unwrap_or_else(|| panic!("no {kind:?} entry for {path}: {:#?}", status.entries))
}

fn paths(status: &RepositoryStatus) -> Vec<&str> {
    status
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect()
}

fn text(added: u64, deleted: u64) -> Option<LineStats> {
    Some(LineStats::Text { added, deleted })
}

fn committed_repo() -> TempRepo {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "one\ntwo\nthree\n");
    repo.write("b.txt", "bee\n");
    repo.commit_all("init");
    repo
}

#[test]
fn a_clean_repository_has_no_entries() {
    let repo = committed_repo();
    let status = read(&repo);
    assert!(status.entries.is_empty());
    assert_eq!(status.total_entries, 0);
    assert!(!status.untracked_collapsed);
    assert!(status.counts_available);
    assert_eq!(status.branch.head.as_deref(), Some("main"));
    assert_eq!(
        status.branch.commit.as_deref(),
        Some(repo.git(&["rev-parse", "HEAD"]).as_str())
    );
    assert_eq!(status.branch.upstream, None);
}

#[test]
fn an_empty_repository_is_a_normal_state() {
    let repo = TempRepo::init("main");
    let status = read(&repo);
    assert!(status.entries.is_empty());
    assert_eq!(status.branch.commit, None);
    assert_eq!(status.branch.head.as_deref(), Some("main"));
    assert!(status.counts_available);
}

#[test]
fn counts_changes_before_the_first_commit() {
    let repo = TempRepo::init("main");
    repo.write("staged.txt", "1\n2\n");
    repo.write("loose.txt", "x\n");
    repo.git(&["add", "staged.txt"]);

    let status = read(&repo);
    let staged = entry(&status, "staged.txt", EntryKind::Tracked);
    assert_eq!(staged.staged, Some(ChangeType::Added));
    assert_eq!(staged.unstaged, None);
    assert_eq!(staged.staged_stats, text(2, 0));
    let loose = entry(&status, "loose.txt", EntryKind::Untracked);
    assert_eq!(loose.staged_stats, None);
    assert_eq!(loose.unstaged_stats, None);
    assert!(status.counts_available);
}

#[test]
fn lists_staged_unstaged_and_partially_staged_changes() {
    let repo = committed_repo();
    repo.write("c.txt", "sea\n");
    repo.write("d.txt", "dee\n");
    repo.commit_all("more");

    // a.txt: modified, not staged.
    repo.write("a.txt", "one\nTWO\nthree\nfour\n");
    // b.txt: staged, then modified again.
    repo.write("b.txt", "bee\nbee\n");
    repo.git(&["add", "b.txt"]);
    repo.write("b.txt", "bee\nbee\nbee\n");
    // c.txt: deleted with `git rm`; d.txt: deleted from the working tree only.
    repo.git(&["rm", "-q", "c.txt"]);
    std::fs::remove_file(repo.root.join("d.txt")).unwrap();
    // new.txt: added; later.txt: intent to add.
    repo.write("new.txt", "n\n");
    repo.git(&["add", "new.txt"]);
    repo.write("later.txt", "l1\nl2\n");
    repo.git(&["add", "-N", "later.txt"]);

    let status = read(&repo);
    assert_eq!(status.total_entries, 6);

    let a = entry(&status, "a.txt", EntryKind::Tracked);
    assert_eq!((a.staged, a.unstaged), (None, Some(ChangeType::Modified)));
    assert_eq!(a.unstaged_stats, text(2, 1));
    assert_eq!(a.file_type, Some(FileType::File));

    let b = entry(&status, "b.txt", EntryKind::Tracked);
    assert_eq!(
        (b.staged, b.unstaged),
        (Some(ChangeType::Modified), Some(ChangeType::Modified))
    );
    assert_eq!(b.staged_stats, text(1, 0));
    assert_eq!(b.unstaged_stats, text(1, 0));

    let c = entry(&status, "c.txt", EntryKind::Tracked);
    assert_eq!((c.staged, c.unstaged), (Some(ChangeType::Deleted), None));
    assert_eq!(c.staged_stats, text(0, 1));

    let d = entry(&status, "d.txt", EntryKind::Tracked);
    assert_eq!((d.staged, d.unstaged), (None, Some(ChangeType::Deleted)));
    assert_eq!(d.unstaged_stats, text(0, 1));

    let new = entry(&status, "new.txt", EntryKind::Tracked);
    assert_eq!((new.staged, new.unstaged), (Some(ChangeType::Added), None));

    let later = entry(&status, "later.txt", EntryKind::Tracked);
    assert_eq!(
        (later.staged, later.unstaged),
        (None, Some(ChangeType::Added))
    );
    assert_eq!(later.unstaged_stats, text(2, 0));
}

#[test]
fn a_file_removed_from_the_index_only_is_listed_twice() {
    let repo = committed_repo();
    repo.git(&["rm", "-q", "--cached", "a.txt"]);

    let status = read(&repo);
    let tracked = entry(&status, "a.txt", EntryKind::Tracked);
    let untracked = entry(&status, "a.txt", EntryKind::Untracked);
    assert_eq!(tracked.staged, Some(ChangeType::Deleted));
    // Every entry has its own id, stable across reads.
    assert_ne!(tracked.id, untracked.id);
    let again = read(&repo);
    assert_eq!(entry(&again, "a.txt", EntryKind::Tracked).id, tracked.id);
}

#[test]
fn lists_renames_with_their_previous_path() {
    let repo = committed_repo();
    repo.git(&["mv", "a.txt", "renamed.txt"]);
    repo.git(&["mv", "b.txt", "moved.txt"]);
    repo.write("moved.txt", "bee\nmore\n");

    let status = read(&repo);
    let renamed = entry(&status, "renamed.txt", EntryKind::Tracked);
    assert_eq!(renamed.staged, Some(ChangeType::Renamed));
    assert_eq!(renamed.unstaged, None);
    assert_eq!(renamed.original_path.as_deref(), Some("a.txt"));
    assert_eq!(renamed.similarity, Some(100));
    assert_eq!(renamed.staged_stats, text(0, 0));

    let moved = entry(&status, "moved.txt", EntryKind::Tracked);
    assert_eq!(
        (moved.staged, moved.unstaged),
        (Some(ChangeType::Renamed), Some(ChangeType::Modified))
    );
    assert_eq!(moved.original_path.as_deref(), Some("b.txt"));
    assert_eq!(moved.unstaged_stats, text(1, 0));
    assert_eq!(status.total_entries, 2);
}

#[test]
fn counts_binary_files_without_lines() {
    let repo = committed_repo();
    std::fs::write(repo.root.join("image.bin"), [0u8, 1, 2, 0, 255]).unwrap();
    repo.git(&["add", "image.bin"]);

    let status = read(&repo);
    let image = entry(&status, "image.bin", EntryKind::Tracked);
    assert_eq!(image.staged_stats, Some(LineStats::Binary));
}

#[test]
fn lists_conflicts_first() {
    let repo = committed_repo();
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("a.txt", "theirs\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("a.txt", "ours\n");
    repo.commit_all("ours");
    repo.write("zzz.txt", "untracked\n");
    assert!(!repo.git_may_fail(&["merge", "-q", "other"]));
    repo.write("b.txt", "changed during the merge\n");

    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();
    let snapshot = session.read_status().unwrap();
    assert_eq!(snapshot.repository.operations, [RepositoryOperation::Merge]);
    let status = snapshot.status;
    assert_eq!(paths(&status), ["a.txt", "b.txt", "zzz.txt"]);
    let conflict = &status.entries[0];
    assert_eq!(conflict.kind, EntryKind::Conflicted);
    assert_eq!(conflict.conflict, Some(ConflictType::BothModified));
    assert_eq!(conflict.staged_stats, None);
}

#[test]
fn reports_a_detached_head() {
    let repo = committed_repo();
    let commit = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["checkout", "-q", "--detach"]);

    let status = read(&repo);
    assert_eq!(status.branch.head, None);
    assert_eq!(status.branch.commit, Some(commit));
}

#[test]
fn reports_the_upstream_without_contacting_it() {
    let repo = committed_repo();
    let base = repo.git(&["rev-parse", "HEAD"]);
    // The remote does not exist: Commitly only compares local references.
    let missing = repo.marker("missing-remote.git");
    repo.git(&["remote", "add", "origin", &file_url(&missing)]);
    repo.git(&["config", "branch.main.remote", "origin"]);
    repo.git(&["config", "branch.main.merge", "refs/heads/main"]);
    let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let theirs = repo.git(&["commit-tree", &tree, "-p", &base, "-m", "theirs"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", &theirs]);
    for message in ["one", "two"] {
        repo.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    let status = read(&repo);
    assert_eq!(status.branch.upstream.as_deref(), Some("origin/main"));
    assert_eq!(status.branch.ahead, Some(2));
    assert_eq!(status.branch.behind, Some(1));
}

#[test]
fn leaves_out_ignored_files() {
    let repo = TempRepo::init("main");
    repo.write(".gitignore", "*.log\nbuild/\n");
    repo.commit_all("init");
    repo.write("debug.log", "x\n");
    repo.write("build/output.txt", "x\n");
    repo.write("kept.txt", "x\n");

    assert_eq!(paths(&read(&repo)), ["kept.txt"]);
}

#[test]
fn lists_every_untracked_file_in_new_folders() {
    let repo = committed_repo();
    repo.write("new/deep/one.txt", "1\n");
    repo.write("new/two.txt", "2\n");

    let status = read(&repo);
    assert_eq!(paths(&status), ["new/deep/one.txt", "new/two.txt"]);
    assert!(status
        .entries
        .iter()
        .all(|entry| entry.kind == EntryKind::Untracked));
}

#[test]
fn never_looks_inside_a_nested_repository() {
    let repo = committed_repo();
    let nested = repo.root.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    run_git(&nested, &["init", "-q", "-b", "main"]);
    std::fs::write(nested.join("inside.txt"), "x\n").unwrap();

    let status = read(&repo);
    assert_eq!(paths(&status), ["nested/"]);
    assert_eq!(status.entries[0].kind, EntryKind::UntrackedDirectory);
}

#[cfg(unix)]
#[test]
fn never_follows_a_link_to_a_folder_outside() {
    let repo = committed_repo();
    let outside = repo.marker("outside");
    std::fs::create_dir_all(outside.join("sub")).unwrap();
    std::fs::write(outside.join("sub").join("secret.txt"), "x\n").unwrap();
    std::os::unix::fs::symlink(&outside, repo.root.join("link")).unwrap();

    let status = read(&repo);
    assert_eq!(paths(&status), ["link"]);
    assert_eq!(status.entries[0].kind, EntryKind::Untracked);
}

#[cfg(unix)]
#[test]
fn reports_a_file_replaced_by_a_link() {
    let repo = committed_repo();
    std::fs::remove_file(repo.root.join("a.txt")).unwrap();
    std::os::unix::fs::symlink("b.txt", repo.root.join("a.txt")).unwrap();

    let status = read(&repo);
    let a = entry(&status, "a.txt", EntryKind::Tracked);
    assert_eq!(a.unstaged, Some(ChangeType::TypeChanged));
    assert_eq!(a.file_type, Some(FileType::Symlink));
}

#[test]
fn keeps_submodules_opaque() {
    let library = TempRepo::init_in("library", "main");
    library.write("lib.txt", "1\n");
    library.commit_all("init");
    let repo = committed_repo();
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        &file_url(&library.root),
        "lib",
    ]);
    repo.commit_all("add submodule");
    let submodule = repo.root.join("lib");

    // Changes inside the submodule only: not reported (Git never reads its
    // working tree).
    std::fs::write(submodule.join("lib.txt"), "dirty\n").unwrap();
    std::fs::write(submodule.join("untracked.txt"), "x\n").unwrap();
    assert!(read(&repo).entries.is_empty());

    // A new commit in the submodule: reported as a change of the recorded commit.
    run_git(&submodule, &["commit", "-q", "-am", "next"]);
    let status = read(&repo);
    let lib = entry(&status, "lib", EntryKind::Tracked);
    assert_eq!(lib.unstaged, Some(ChangeType::Modified));
    assert_eq!(lib.file_type, Some(FileType::Submodule));
    assert_eq!(
        lib.submodule,
        Some(SubmoduleState {
            commit_changed: true,
            tracked_changes: false,
            untracked_changes: false,
        })
    );
    assert_eq!(status.total_entries, 1);
}

#[test]
fn keeps_tracked_changes_when_the_list_is_cut() {
    let repo = committed_repo();
    repo.write("a.txt", "changed\n");
    repo.write("b.txt", "changed\n");
    let many = repo.root.join("many");
    std::fs::create_dir_all(&many).unwrap();
    for index in 0..10_005 {
        std::fs::write(many.join(format!("{index:05}.txt")), "x").unwrap();
    }

    let status = read(&repo);
    assert_eq!(status.total_entries, 10_007);
    assert_eq!(status.entries.len(), 10_000);
    assert_eq!(&paths(&status)[..3], ["a.txt", "b.txt", "many/00000.txt"]);
    assert!(!status.untracked_collapsed);
}

#[test]
fn collapses_untracked_folders_when_the_full_list_is_too_large() {
    let repo = committed_repo();
    repo.write("a.txt", "changed\n");
    for index in 0..50 {
        repo.write(&format!("many/file{index:02}.txt"), "x");
    }
    let limits = StatusLimits {
        max_output: 400,
        ..StatusLimits::default()
    };

    let status = read_with(&repo, &limits);
    assert!(status.untracked_collapsed);
    assert_eq!(paths(&status), ["a.txt", "many/"]);
    assert_eq!(status.entries[1].kind, EntryKind::UntrackedDirectory);
}

#[test]
fn lists_changes_of_a_partial_clone_without_downloading_anything() {
    let seed = TempRepo::init_in("seed", "main");
    seed.write("a.txt", "one\n");
    seed.commit_all("init");
    let server = seed.marker("server.git");
    run_git(
        seed.root.parent().unwrap(),
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            server.to_str().unwrap(),
        ],
    );
    seed.git(&["push", "-q", server.to_str().unwrap(), "main"]);
    run_git(&server, &["config", "uploadpack.allowFilter", "true"]);
    let client = seed.marker("client");
    run_git(
        seed.root.parent().unwrap(),
        &[
            "clone",
            "-q",
            "--filter=blob:none",
            "--no-checkout",
            &file_url(&server),
            client.to_str().unwrap(),
        ],
    );
    let objects = || run_git(&client, &["count-objects", "-v"]);
    let before = objects();

    // Without checkout, the index is empty: every file reads as deleted. The
    // list needs no file content; the line counts do, and are left out.
    let status = read_at(&client, &StatusLimits::default());
    let a = entry(&status, "a.txt", EntryKind::Tracked);
    assert_eq!(a.staged, Some(ChangeType::Deleted));
    assert!(!status.counts_available);
    assert_eq!(a.staged_stats, None);
    assert_eq!(objects(), before, "no object may be downloaded");
}

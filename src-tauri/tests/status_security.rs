//! Reading the status of a hostile repository never runs anything it
//! declares, never writes to it, and fails safely. The Git LFS settings a
//! repository may not declare, and the writes accepted from Git LFS, are
//! covered by `git_lfs.rs`.
//!
//! Every protection test starts with a control: plain Git does run the
//! program, so a regression would make the test fail.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commitly_lib::git::repository::open_repository;
use commitly_lib::session::RepositorySession;
use common::{file_url, marker_command, run_git, setup_command, snapshot, TempRepo};

fn committed_repo() -> TempRepo {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "one\n");
    repo.write("b.txt", "bee\n");
    repo.commit_all("init");
    repo
}

/// Plain Git with `GIT_OPTIONAL_LOCKS=0`, as Commitly runs it. The exit
/// status is ignored: only whether the program ran matters.
fn plain_git(cwd: &Path, args: &[&str]) {
    setup_command(cwd, args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .unwrap();
}

fn assert_ran(marker: &Path, context: &str) {
    assert!(marker.exists(), "control failed: {context}");
    std::fs::remove_file(marker).unwrap();
}

fn assert_never_ran(marker: &Path, what: &str) {
    assert!(!marker.exists(), "{what} ran through Commitly");
}

fn open_session(repo: &TempRepo) -> RepositorySession {
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();
    session
}

/// Reads the status and checks that nothing in the repository changed.
fn read_unchanged(repo: &TempRepo) {
    let before = snapshot(&repo.root);
    open_session(repo).read_status().unwrap();
    assert_eq!(
        snapshot(&repo.root),
        before,
        "the read wrote to the repository"
    );
}

#[test]
fn the_repositorys_filters_never_run() {
    let repo = committed_repo();
    repo.write(".gitattributes", "*.txt filter=evil\n");
    repo.commit_all("attributes");
    let marker = repo.marker("filter-ran");
    let command = marker_command(&marker);
    for key in ["clean", "smudge", "process"] {
        repo.git(&["config", &format!("filter.evil.{key}"), &command]);
    }
    // a.txt: same content, new time, so Git must read it to compare.
    // b.txt: changed, so its line counts must be computed.
    repo.touch_mtime("a.txt");
    repo.write("b.txt", "bee\nbee\n");

    plain_git(&repo.root, &["status", "--porcelain"]);
    assert_ran(&marker, "plain git status runs the clean filter");
    plain_git(&repo.root, &["diff-files", "--numstat"]);
    assert_ran(&marker, "plain git diff-files runs the clean filter");

    let session = open_session(&repo);
    let before = snapshot(&repo.root);
    let snapshot_read = session.read_status().unwrap();
    assert_eq!(snapshot(&repo.root), before);
    assert_eq!(snapshot_read.repository.disabled_filters, ["evil"]);
    assert!(snapshot_read.status.counts_available);
    assert_never_ran(&marker, "a filter declared by the repository");
}

#[test]
fn a_filter_added_after_opening_is_neutralized_on_the_next_read() {
    let repo = committed_repo();
    let session = open_session(&repo);
    session.read_status().unwrap();

    let marker = repo.marker("filter-ran");
    repo.git(&["config", "filter.late.clean", &marker_command(&marker)]);
    repo.write(".gitattributes", "*.txt filter=late\n");
    repo.write("b.txt", "bee\nbee\n");
    repo.touch_mtime("a.txt");
    plain_git(&repo.root, &["diff-files", "--numstat"]);
    assert_ran(&marker, "plain git runs the new filter");

    let read = session.read_status().unwrap();
    assert_eq!(read.repository.disabled_filters, ["late"]);
    assert_never_ran(&marker, "a filter added after opening");
}

#[test]
fn diff_programs_never_run() {
    let repo = committed_repo();
    let external = repo.marker("external-ran");
    let driver = repo.marker("driver-ran");
    let textconv = repo.marker("textconv-ran");
    repo.git(&["config", "diff.external", &marker_command(&external)]);
    repo.git(&["config", "diff.evil.command", &marker_command(&driver)]);
    repo.git(&[
        "config",
        "diff.evil.textconv",
        &format!("{}; cat", marker_command(&textconv)),
    ]);
    repo.write(".gitattributes", "b.txt diff=evil\n");
    repo.commit_all("attributes");
    repo.write("a.txt", "one\ntwo\n");
    repo.write("b.txt", "bee\nbee\n");
    repo.git(&["add", "a.txt"]);

    plain_git(&repo.root, &["diff", "HEAD", "--", "a.txt"]);
    assert_ran(&external, "plain git diff runs diff.external");
    plain_git(&repo.root, &["diff", "--", "b.txt"]);
    assert_ran(&driver, "plain git diff runs the diff driver");
    plain_git(&repo.root, &["diff", "--no-ext-diff", "--", "b.txt"]);
    assert_ran(&textconv, "plain git diff runs textconv");

    read_unchanged(&repo);
    assert_never_ran(&external, "diff.external");
    assert_never_ran(&driver, "a diff driver command");
    assert_never_ran(&textconv, "a textconv program");
}

#[test]
fn settings_that_make_git_update_the_index_write_nothing() {
    let repo = committed_repo();
    for (key, value) in [
        ("core.untrackedCache", "true"),
        ("core.splitIndex", "true"),
        ("index.skipHash", "false"),
    ] {
        repo.git(&["config", key, value]);
    }
    repo.write("new/file.txt", "x\n");
    repo.write("b.txt", "bee\nbee\n");
    repo.touch_mtime("a.txt");

    // Control: plain `git status` (with optional locks) rewrites the index.
    let control = committed_repo();
    control.git(&["config", "core.untrackedCache", "true"]);
    control.write("new/file.txt", "x\n");
    let index = control.root.join(".git").join("index");
    let before = std::fs::read(&index).unwrap();
    control.git(&["status", "--porcelain"]);
    assert_ne!(
        std::fs::read(&index).unwrap(),
        before,
        "control: plain git status writes the index"
    );

    read_unchanged(&repo);
    read_unchanged(&repo);
}

enum HookLocation {
    /// `.git/hooks`, where a cloned repository cannot put anything but where
    /// any local tool can.
    Default,
    /// A folder named by `core.hooksPath` in the repository's configuration.
    Configured,
}

/// A repository with a `post-index-change` hook (run whenever Git writes the
/// index) and a file Git has to re-read.
fn repo_with_hook(location: &HookLocation) -> (TempRepo, PathBuf) {
    let repo = committed_repo();
    let marker = repo.marker("hook-ran");
    let hooks = match location {
        HookLocation::Default => repo.root.join(".git").join("hooks"),
        HookLocation::Configured => {
            let hooks = repo.root.join("tools").join("hooks");
            repo.git(&["config", "core.hooksPath", "tools/hooks"]);
            hooks
        }
    };
    std::fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("post-index-change");
    std::fs::write(&hook, format!("#!/bin/sh\n{}\n", marker_command(&marker))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    repo.touch_mtime("a.txt");
    (repo, marker)
}

#[test]
fn hooks_never_run() {
    for location in [HookLocation::Default, HookLocation::Configured] {
        // Control: `git diff` refreshes the index, which fires the hook.
        let (control, marker) = repo_with_hook(&location);
        plain_git(&control.root, &["diff"]);
        assert_ran(&marker, "plain git diff fires post-index-change");

        // Even a command that does write the index runs no hook through
        // Commitly (Commitly itself never runs `git diff`).
        let (repo, marker) = repo_with_hook(&location);
        open_repository(repo.path_str())
            .unwrap()
            .git()
            .args(["diff", "--no-ext-diff", "--no-textconv"])
            .run()
            .unwrap();
        assert_never_ran(&marker, "a hook");

        // The status read writes nothing, so it has nothing to fire.
        let (repo, marker) = repo_with_hook(&location);
        read_unchanged(&repo);
        assert_never_ran(&marker, "a hook");
    }
}

#[test]
fn a_submodules_own_configuration_is_never_used() {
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
    // The superproject asks for full submodule status.
    repo.git(&[
        "config",
        "-f",
        ".gitmodules",
        "submodule.lib.ignore",
        "none",
    ]);
    repo.commit_all("add submodule");
    repo.git(&["config", "submodule.lib.ignore", "none"]);

    // The submodule's own configuration declares a filter. The guard never
    // scans it (Git reads only its repository-format settings), so the filter
    // must never be used.
    let submodule = repo.root.join("lib");
    let marker = repo.marker("submodule-filter-ran");
    run_git(
        &submodule,
        &["config", "filter.inner.clean", &marker_command(&marker)],
    );
    std::fs::write(submodule.join(".gitattributes"), "*.txt filter=inner\n").unwrap();
    std::fs::write(submodule.join("lib.txt"), "2\n").unwrap();

    plain_git(
        &repo.root,
        &["status", "--porcelain", "--ignore-submodules=none"],
    );
    assert_ran(&marker, "plain git status runs the submodule's filter");

    let before = snapshot(&repo.root);
    let read = open_session(&repo).read_status().unwrap();
    assert_eq!(snapshot(&repo.root), before);
    assert!(read.repository.disabled_filters.is_empty());
    assert!(read.status.entries.is_empty(), "{:?}", read.status.entries);
    assert_never_ran(&marker, "a submodule's filter");
}

#[test]
fn a_worktree_moved_outside_after_opening_closes_the_repository() {
    let repo = committed_repo();
    let session = open_session(&repo);
    let outside = repo.marker("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), "x\n").unwrap();
    repo.git(&["config", "core.worktree", outside.to_str().unwrap()]);

    assert_eq!(
        session.read_status().unwrap_err().code(),
        "worktree_outside_repository"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn an_unsafe_filter_name_after_opening_closes_the_repository() {
    let repo = committed_repo();
    let session = open_session(&repo);
    repo.git(&["config", "filter.a=b.clean", "anything"]);

    assert_eq!(
        session.read_status().unwrap_err().code(),
        "unsafe_configuration"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn a_deleted_repository_is_reported_and_closed() {
    let repo = committed_repo();
    let session = open_session(&repo);
    std::fs::remove_dir_all(&repo.root).unwrap();

    assert_eq!(
        session.read_status().unwrap_err().code(),
        "repository_unavailable"
    );
    assert_eq!(session.current().unwrap_err().code(), "no_repository_open");
}

#[test]
fn reading_without_an_open_repository_is_refused() {
    let session = RepositorySession::new();
    assert_eq!(
        session.read_status().unwrap_err().code(),
        "no_repository_open"
    );
}

#[test]
fn a_corrupt_index_fails_without_closing_the_repository() {
    let repo = committed_repo();
    let session = open_session(&repo);
    std::fs::write(repo.root.join(".git").join("index"), b"not an index").unwrap();

    assert_eq!(session.read_status().unwrap_err().code(), "git_failed");
    assert!(session.current().is_ok());
}

#[test]
fn concurrent_reads_all_succeed() {
    let repo = committed_repo();
    repo.write("a.txt", "changed\n");
    let session = Arc::new(open_session(&repo));
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let session = Arc::clone(&session);
            std::thread::spawn(move || session.read_status().unwrap().status)
        })
        .collect();
    let results: Vec<_> = readers
        .into_iter()
        .map(|reader| reader.join().unwrap())
        .collect();
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
    assert_eq!(results[0].entries.len(), 1);
}

/// A `.gitignore` that is a named pipe blocks `git status` forever: only the
/// timeout stops it. Both attempts (full list, then collapsed) are stopped,
/// and no Git process is left behind.
#[cfg(unix)]
#[test]
fn a_status_that_never_finishes_times_out() {
    use commitly_lib::git::status::StatusLimits;
    use std::time::{Duration, Instant};

    let repo = committed_repo();
    let fifo = repo.root.join(".gitignore");
    let created = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(created.success());
    let session = open_session(&repo);
    let limits = StatusLimits {
        timeout: Duration::from_secs(1),
        ..StatusLimits::default()
    };

    let started = Instant::now();
    let error = session.read_status_with(&limits).unwrap_err();
    assert_eq!(error.code(), "git_timeout");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_secs(2) && elapsed < Duration::from_secs(10),
        "{elapsed:?}"
    );
    // A timeout does not close the repository.
    assert!(session.current().is_ok());
    #[cfg(target_os = "linux")]
    assert_eq!(processes_in(&repo.root), Vec::<u32>::new());
}

/// Processes whose working directory is inside `root` (Linux only).
#[cfg(target_os = "linux")]
fn processes_in(root: &Path) -> Vec<u32> {
    std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let cwd = std::fs::read_link(entry.path().join("cwd")).ok()?;
            cwd.starts_with(root).then_some(pid)
        })
        .collect()
}

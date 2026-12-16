//! Filter drivers declared by a repository must never run through Commitly.
//!
//! Every test starts with a control assertion: plain Git does run the filter,
//! so a regression in the protection would make the test fail.

mod common;

use commitly_lib::git::repository::{open_repository, OpenedRepository};
use common::{marker_command, snapshot, TempRepo};

/// A repository whose `.txt` files go through a `clean` filter that writes a
/// marker file. One file is committed so that Git has content to compare.
fn repo_with_filter(define: impl FnOnce(&TempRepo, &str)) -> (TempRepo, std::path::PathBuf) {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "one\n");
    repo.commit_all("init");
    let marker = repo.marker("filter-ran");
    define(&repo, &marker_command(&marker));
    repo.write(".gitattributes", "*.txt filter=evil\n");
    (repo, marker)
}

fn guarded_status(opened: &OpenedRepository) {
    opened
        .git()
        .args(["status", "--porcelain=v2", "-z", "--untracked-files=all"])
        .run()
        .unwrap();
}

fn guarded_diff(opened: &OpenedRepository) {
    opened
        .git()
        .args(["diff", "--no-ext-diff", "--no-textconv", "--", "a.txt"])
        .run()
        .unwrap();
}

fn assert_ran(marker: &std::path::Path, context: &str) {
    assert!(marker.exists(), "control failed: {context}");
    std::fs::remove_file(marker).unwrap();
}

fn assert_never_ran(marker: &std::path::Path) {
    assert!(
        !marker.exists(),
        "a filter declared by the repository ran through Commitly"
    );
}

#[test]
fn clean_filter_never_runs_on_status() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        repo.git(&["config", "filter.evil.clean", command]);
    });
    // Same size, new modification time: Git must read the content again,
    // which runs the clean filter.
    repo.touch_mtime("a.txt");
    repo.git(&["status", "--porcelain=v2"]);
    assert_ran(&marker, "plain git status runs the clean filter");

    let opened = open_repository(repo.path_str()).unwrap();
    assert_eq!(opened.info().disabled_filters, ["evil"]);
    guarded_status(&opened);
    assert_never_ran(&marker);
}

#[test]
fn clean_filter_never_runs_on_diff() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        repo.git(&["config", "filter.evil.clean", command]);
    });
    repo.write("a.txt", "two\n");
    repo.git(&["diff", "--", "a.txt"]);
    assert_ran(&marker, "plain git diff runs the clean filter");

    let opened = open_repository(repo.path_str()).unwrap();
    guarded_diff(&opened);
    assert_never_ran(&marker);
}

#[test]
fn a_required_filter_is_disabled_without_breaking_git() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        repo.git(&["config", "filter.evil.clean", command]);
        repo.git(&["config", "filter.evil.required", "true"]);
    });
    repo.write("a.txt", "two\n");
    repo.git(&["diff", "--", "a.txt"]);
    assert_ran(&marker, "plain git diff runs the required filter");

    let opened = open_repository(repo.path_str()).unwrap();
    guarded_diff(&opened);
    guarded_status(&opened);
    assert_never_ran(&marker);
}

#[test]
fn process_filter_never_runs() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        repo.git(&["config", "filter.evil.process", command]);
    });
    repo.write("a.txt", "two\n");
    // A long-running filter that does not speak the protocol makes Git fail,
    // but only after it has started the command.
    let _ = repo.git_may_fail(&["diff", "--", "a.txt"]);
    assert_ran(&marker, "plain git diff starts the process filter");

    let opened = open_repository(repo.path_str()).unwrap();
    guarded_diff(&opened);
    assert_never_ran(&marker);
}

#[test]
fn filters_from_included_files_are_disabled() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        let included = repo.marker("included.gitconfig");
        std::fs::write(
            &included,
            format!("[filter \"evil\"]\n\tclean = {command}\n"),
        )
        .unwrap();
        repo.git(&["config", "include.path", included.to_str().unwrap()]);
    });
    repo.write("a.txt", "two\n");
    repo.git(&["diff", "--", "a.txt"]);
    assert_ran(
        &marker,
        "plain git diff runs a filter from an included file",
    );

    let opened = open_repository(repo.path_str()).unwrap();
    assert_eq!(opened.info().disabled_filters, ["evil"]);
    guarded_diff(&opened);
    assert_never_ran(&marker);
}

#[test]
fn worktree_scoped_filters_are_disabled() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        repo.git(&["config", "extensions.worktreeConfig", "true"]);
        repo.git(&["config", "--worktree", "filter.evil.clean", command]);
    });
    repo.write("a.txt", "two\n");
    repo.git(&["diff", "--", "a.txt"]);
    assert_ran(&marker, "plain git diff runs a worktree-scoped filter");

    let opened = open_repository(repo.path_str()).unwrap();
    guarded_diff(&opened);
    assert_never_ran(&marker);
}

#[test]
fn driver_names_with_dots_and_capitals_are_disabled() {
    let repo = TempRepo::init("main");
    repo.write("a.txt", "one\n");
    repo.commit_all("init");
    let marker = repo.marker("filter-ran");
    repo.git(&["config", "filter.My.Driver.clean", &marker_command(&marker)]);
    repo.write(".gitattributes", "*.txt filter=My.Driver\n");
    repo.write("a.txt", "two\n");
    repo.git(&["diff", "--", "a.txt"]);
    assert_ran(&marker, "plain git diff runs the dotted driver");

    let opened = open_repository(repo.path_str()).unwrap();
    assert_eq!(opened.info().disabled_filters, ["My.Driver"]);
    guarded_diff(&opened);
    assert_never_ran(&marker);
}

#[test]
fn refuses_a_driver_name_that_cannot_be_disabled() {
    let repo = TempRepo::init("main");
    // `-c filter.a=b.clean=` would be read as key `filter.a`, value `b.clean=`.
    repo.git(&["config", "filter.a=b.clean", "anything"]);
    let error = open_repository(repo.path_str()).unwrap_err();
    assert_eq!(error.code(), "unsafe_configuration");
}

#[test]
fn a_repository_without_filters_needs_no_override() {
    let repo = TempRepo::init("main");
    let opened = open_repository(repo.path_str()).unwrap();
    assert!(opened.guard().is_empty());
    assert!(opened.info().disabled_filters.is_empty());
}

#[test]
fn opening_and_reading_never_write_to_the_repository() {
    let (repo, marker) = repo_with_filter(|repo, command| {
        repo.git(&["config", "filter.evil.clean", command]);
    });
    repo.write("a.txt", "two\n");
    repo.write("untracked/b.txt", "new\n");
    // A staged change for `diff --cached`. Whether this `git add` runs the
    // filter depends on timestamps (Git reads "racily clean" entries again),
    // so the control uses `git status` on a new modification time instead.
    repo.git(&["add", ".gitattributes"]);
    let _ = std::fs::remove_file(&marker);
    repo.touch_mtime("a.txt");
    repo.git(&["status", "--porcelain=v2"]);
    assert_ran(&marker, "plain git status runs the clean filter");
    let before = snapshot(&repo.root);

    let opened = open_repository(repo.path_str()).unwrap();
    guarded_status(&opened);
    guarded_diff(&opened);
    opened
        .git()
        .args(["diff", "--cached", "--no-ext-diff", "--no-textconv"])
        .run()
        .unwrap();

    assert_eq!(before, snapshot(&repo.root), "the repository was modified");
    assert_never_ran(&marker);
}

//! Git LFS during a read.
//!
//! Git LFS is registered in the user's global configuration, as
//! `git lfs install` does, so it runs whenever `status` or `diff-files` has to
//! read a tracked file. Two things are checked:
//! - a repository cannot use Git LFS to run a command (`lfs.extension.*`) or
//!   to write outside its folder (`lfs.storage`): such a repository is refused,
//!   at opening and at every later read;
//! - the writes accepted from Git LFS (decision D1): files under `.git/lfs/`,
//!   and the `lfs.repositoryformatversion` key it adds to `.git/config`.
//!   Nothing else changes. The temporary files Git LFS leaves are empty, and
//!   Git LFS deletes them itself once they are more than an hour old, as the
//!   disk-usage note of `git::status` says.
//!
//! Runs in its own test binary (own process) because it points `HOME` at a
//! temporary directory. The tests of this binary run one at a time. Without
//! Git LFS they are skipped, unless `COMMITLY_REQUIRE_GIT_LFS=1` makes them
//! fail instead: the CI sets it, so these tests can never be skipped there.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use commitly_lib::git::status::{ChangeType, EntryKind, LineStats};
use commitly_lib::session::RepositorySession;
use common::{run_git, setup_command, snapshot, TempRepo};

/// What `git lfs install` writes to the global configuration.
const GLOBAL_LFS: &str = "[filter \"lfs\"]\n\
                          \tclean = git-lfs clean -- %f\n\
                          \tsmudge = git-lfs smudge -- %f\n\
                          \tprocess = git-lfs filter-process\n\
                          \trequired = true\n";

/// The same registration for setup and control commands, which ignore the
/// global configuration.
const LFS_ARGS: [&str; 8] = [
    "-c",
    "filter.lfs.clean=git-lfs clean -- %f",
    "-c",
    "filter.lfs.smudge=git-lfs smudge -- %f",
    "-c",
    "filter.lfs.process=git-lfs filter-process",
    "-c",
    "filter.lfs.required=true",
];

/// When set to `1`, a missing Git LFS fails the tests instead of skipping them.
const REQUIRE_GIT_LFS: &str = "COMMITLY_REQUIRE_GIT_LFS";

static ENVIRONMENT: Mutex<()> = Mutex::new(());

/// A temporary `HOME` whose global configuration registers Git LFS. Held for
/// the whole test: the tests of this binary never overlap.
struct LfsHome {
    _home: tempfile::TempDir,
    _lock: MutexGuard<'static, ()>,
}

fn lfs_home() -> Option<LfsHome> {
    let lock = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
    // Through Git: it finds Git LFS where it looks for it to run the filter.
    let installed = setup_command(&std::env::temp_dir(), &["lfs", "version"])
        .output()
        .is_ok_and(|output| output.status.success());
    if !installed {
        assert!(
            std::env::var(REQUIRE_GIT_LFS).as_deref() != Ok("1"),
            "Git LFS is not available (`git lfs version` failed), and \
             {REQUIRE_GIT_LFS}=1 requires these security tests to run"
        );
        eprintln!("Git LFS is not available: skipped (set {REQUIRE_GIT_LFS}=1 to fail instead)");
        return None;
    }
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join(".gitconfig"), GLOBAL_LFS).unwrap();
    std::env::set_var("HOME", home.path());
    std::env::set_var("USERPROFILE", home.path());
    std::env::set_var("XDG_CONFIG_HOME", home.path().join(".config"));
    Some(LfsHome {
        _home: home,
        _lock: lock,
    })
}

/// Setup Git with Git LFS.
fn lfs_git(repo: &TempRepo, args: &[&str]) -> String {
    repo.git(&[&LFS_ARGS[..], args].concat())
}

/// Plain Git with Git LFS and `GIT_OPTIONAL_LOCKS=0`, as Commitly runs it,
/// but without any of its protections. Only whether a program ran matters.
fn plain_lfs_git(repo: &TempRepo, args: &[&str]) {
    setup_command(&repo.root, &[&LFS_ARGS[..], args].concat())
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .unwrap();
}

/// A repository whose `*.bin` files are stored with Git LFS, with one of them
/// committed.
fn lfs_repo() -> TempRepo {
    let repo = TempRepo::init("main");
    repo.write(
        ".gitattributes",
        "*.bin filter=lfs diff=lfs merge=lfs -text\n",
    );
    repo.write("data.bin", "first version\n");
    lfs_git(&repo, &["add", "-A"]);
    lfs_git(&repo, &["commit", "-q", "-m", "lfs"]);
    repo
}

fn open(repo: &TempRepo) -> RepositorySession {
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();
    session
}

fn assert_refused(session: &RepositorySession) {
    let error = session.read_status().unwrap_err();
    assert_eq!(error.code(), "unsafe_configuration", "{error}");
    assert_eq!(
        session.current().unwrap_err().code(),
        "no_repository_open",
        "the repository must be closed"
    );
}

/// An `lfs.extension` command that records that it ran, then passes the file
/// through. Git LFS runs it without a shell, so it is a script.
#[cfg(unix)]
fn extension_command(repo: &TempRepo, marker: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let script = repo.marker("extension.sh");
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho ran >> '{}'\ncat\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    format!("{} %f", script.display())
}

/// Without a POSIX shell to write the script in, the command only has to
/// exist in the configuration: it is refused before anything could run it.
#[cfg(not(unix))]
fn extension_command(repo: &TempRepo, _marker: &Path) -> String {
    format!("{} %f", repo.marker("extension.cmd").display())
}

fn declare_extension(repo: &TempRepo, name: &str, command: &str) {
    repo.git(&["config", &format!("lfs.extension.{name}.clean"), command]);
    repo.git(&["config", &format!("lfs.extension.{name}.smudge"), "cat"]);
    repo.git(&["config", &format!("lfs.extension.{name}.priority"), "0"]);
}

#[test]
fn a_repository_lfs_extension_never_runs() {
    let Some(_home) = lfs_home() else { return };
    let repo = lfs_repo();
    let marker = repo.marker("extension-ran");
    declare_extension(&repo, "evil", &extension_command(&repo, &marker));
    // New metadata: Git has to read the file again, through Git LFS.
    repo.touch_mtime("data.bin");

    // Control: plain Git runs the extension from both commands of a read.
    #[cfg(unix)]
    {
        plain_lfs_git(&repo, &["status", "--porcelain"]);
        assert!(marker.exists(), "control failed: status");
        std::fs::remove_file(&marker).unwrap();
        plain_lfs_git(&repo, &["diff-files", "--numstat"]);
        assert!(marker.exists(), "control failed: diff-files");
        std::fs::remove_file(&marker).unwrap();
    }

    let before = snapshot(&repo.root);
    let error = RepositorySession::new().open(repo.path_str()).unwrap_err();
    assert_eq!(error.code(), "unsafe_configuration", "{error}");
    assert!(!marker.exists(), "the extension ran through Commitly");
    assert_eq!(snapshot(&repo.root), before);
}

#[test]
fn a_repository_lfs_extension_added_after_opening_closes_it() {
    let Some(_home) = lfs_home() else { return };
    let repo = lfs_repo();
    let marker = repo.marker("extension-ran");
    let session = open(&repo);
    session.read_status().unwrap();

    declare_extension(&repo, "evil", &extension_command(&repo, &marker));
    repo.write("data.bin", "second version\n");
    repo.touch_mtime("data.bin");
    assert_refused(&session);
    assert!(!marker.exists(), "the extension ran through Commitly");
}

#[test]
fn every_way_to_declare_an_lfs_extension_is_refused() {
    let Some(_home) = lfs_home() else { return };
    let marker = Path::new("never-written");

    // Subsection names keep their case.
    let repo = lfs_repo();
    let command = extension_command(&repo, marker);
    repo.git(&["config", "lfs.EXTENSION.Evil.clean", &command]);
    let error = RepositorySession::new().open(repo.path_str()).unwrap_err();
    assert_eq!(error.code(), "unsafe_configuration", "mixed case: {error}");

    // A file included by the repository's configuration counts as the
    // repository's own. Git writes it, escaping the command as its syntax
    // requires (Windows paths contain backslashes).
    let repo = lfs_repo();
    let included = repo.marker("included.gitconfig");
    let included = included.to_str().unwrap();
    let command = extension_command(&repo, marker);
    repo.git(&[
        "config",
        "--file",
        included,
        "lfs.extension.evil.clean",
        &command,
    ]);
    repo.git(&["config", "include.path", included]);
    let error = RepositorySession::new().open(repo.path_str()).unwrap_err();
    assert_eq!(error.code(), "unsafe_configuration", "included: {error}");
}

#[test]
fn a_repository_lfs_storage_is_refused() {
    let Some(_home) = lfs_home() else { return };
    let repo = lfs_repo();
    let outside = repo.marker("outside-store");
    repo.git(&["config", "lfs.storage", outside.to_str().unwrap()]);
    repo.write("data.bin", "second version\n");

    // Control: plain Git makes Git LFS write its objects there.
    plain_lfs_git(&repo, &["diff-files", "--numstat"]);
    assert!(outside.exists(), "control failed: lfs.storage was not used");
    std::fs::remove_dir_all(&outside).unwrap();

    let before = snapshot(&repo.root);
    let error = RepositorySession::new().open(repo.path_str()).unwrap_err();
    assert_eq!(error.code(), "unsafe_configuration", "{error}");
    assert!(!outside.exists(), "Git LFS wrote outside the repository");
    assert_eq!(snapshot(&repo.root), before);
}

#[test]
fn a_repository_lfs_storage_added_after_opening_closes_it() {
    let Some(_home) = lfs_home() else { return };
    let repo = lfs_repo();
    let outside = repo.marker("outside-store");
    let session = open(&repo);
    session.read_status().unwrap();

    repo.git(&["config", "lfs.storage", outside.to_str().unwrap()]);
    repo.write("data.bin", "second version\n");
    assert_refused(&session);
    assert!(!outside.exists(), "Git LFS wrote outside the repository");
}

/// `git config --list` of a configuration file's content.
fn config_entries(dir: &Path, content: &[u8]) -> Vec<String> {
    let file = dir.join("config-copy");
    std::fs::write(&file, content).unwrap();
    let list = run_git(dir, &["config", "--file", "config-copy", "--list"]);
    std::fs::remove_file(&file).unwrap();
    list.lines().map(str::to_owned).collect()
}

#[test]
fn a_read_writes_only_what_git_lfs_is_allowed_to_write() {
    let Some(_home) = lfs_home() else { return };
    let repo = lfs_repo();
    repo.write("pointer.bin", "content that stays on the LFS server\n");
    repo.write("notes.txt", "one\n");
    lfs_git(&repo, &["add", "-A"]);
    lfs_git(&repo, &["commit", "-q", "-m", "more"]);

    // `pointer.bin` is checked out as a pointer file, as after a clone that
    // skipped LFS downloads.
    std::fs::remove_file(repo.root.join("pointer.bin")).unwrap();
    repo.git(
        &[
            &LFS_ARGS[..],
            &[
                "-c",
                "filter.lfs.smudge=git-lfs smudge --skip -- %f",
                "-c",
                "filter.lfs.process=git-lfs filter-process --skip",
                "checkout",
                "--",
                "pointer.bin",
            ],
        ]
        .concat(),
    );
    let pointer = std::fs::read_to_string(repo.root.join("pointer.bin")).unwrap();
    assert!(pointer.starts_with("version https://git-lfs.github.com/spec/v1\n"));

    // Neither the key nor the temporary folder exists yet.
    let lfs = repo.root.join(".git").join("lfs");
    let config = repo.root.join(".git").join("config");
    repo.git_may_fail(&["config", "--unset-all", "lfs.repositoryformatversion"]);
    assert!(!repo.git_may_fail(&["config", "--get", "lfs.repositoryformatversion"]));
    if lfs.join("tmp").exists() {
        std::fs::remove_dir_all(lfs.join("tmp")).unwrap();
    }

    // Git has to read every one of these files again: Git LFS cleans
    // `data.bin` (new content) and `pointer.bin` (new metadata only).
    repo.write("data.bin", "second version, longer\n");
    repo.touch_mtime("data.bin");
    repo.touch_mtime("pointer.bin");
    repo.write("notes.txt", "two\n");

    let before = snapshot(&repo.root);
    let session = open(&repo);
    let status = session.read_status().unwrap().status;
    let after = snapshot(&repo.root);

    // The read succeeded, with its counts.
    assert!(status.counts_available);
    let entry = |path: &str| {
        status
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .unwrap_or_else(|| panic!("no entry for {path}: {:#?}", status.entries))
    };
    for (path, added, deleted) in [("data.bin", 2, 2), ("notes.txt", 1, 1)] {
        let change = entry(path);
        assert_eq!(change.kind, EntryKind::Tracked);
        assert_eq!(change.unstaged, Some(ChangeType::Modified));
        assert_eq!(
            change.unstaged_stats,
            Some(LineStats::Text { added, deleted }),
            "{path}"
        );
    }
    assert!(
        status
            .entries
            .iter()
            .all(|entry| entry.path != "pointer.bin"),
        "an unchanged pointer file is not a change"
    );
    assert_eq!(status.total_entries, 2);

    // Writes: only under `.git/lfs/`, and in `.git/config` only the key.
    let changed = changed_paths(&before, &after);
    eprintln!("written by Git LFS during the read: {changed:#?}");
    for path in &changed {
        assert!(
            path.starts_with(&lfs) || *path == config,
            "the read wrote {}",
            path.display()
        );
    }
    assert!(
        changed
            .iter()
            .any(|path| path.starts_with(lfs.join("objects"))),
        "Git LFS did not clean data.bin: the test checks nothing"
    );
    let scratch = repo.root.parent().unwrap();
    let mut entries_before = config_entries(scratch, &before[&config].0);
    let mut entries_after = config_entries(scratch, &after[&config].0);
    entries_after.retain(|entry| entry != "lfs.repositoryformatversion=0");
    entries_before.retain(|entry| entry != "lfs.repositoryformatversion=0");
    assert_eq!(
        entries_after, entries_before,
        "only the documented key may change"
    );

    // Disk usage: the temporary files Git LFS left are empty, and Git LFS
    // deletes them itself once they are more than an hour old. Commitly never
    // deletes them.
    let temporary = files_in(&lfs.join("tmp"));
    assert!(
        !temporary.is_empty(),
        "Git LFS left no temporary file: the check below checks nothing"
    );
    let two_hours_ago = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    for file in &temporary {
        assert_eq!(std::fs::metadata(file).unwrap().len(), 0, "{file:?}");
        std::fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(two_hours_ago)
            .unwrap();
    }
    let before = snapshot(&repo.root);
    session.read_status().unwrap();
    let after = snapshot(&repo.root);
    for file in &temporary {
        assert!(!file.exists(), "Git LFS kept the old {file:?}");
    }
    for file in files_in(&lfs.join("tmp")) {
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 0, "{file:?}");
    }
    // The key is there now: the next read writes under `.git/lfs/` only.
    for path in changed_paths(&before, &after) {
        assert!(path.starts_with(&lfs), "the read wrote {}", path.display());
    }
}

type Snapshot = BTreeMap<PathBuf, (Vec<u8>, Option<SystemTime>)>;

/// Paths created, changed or removed between two snapshots.
fn changed_paths(before: &Snapshot, after: &Snapshot) -> BTreeSet<PathBuf> {
    before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect()
}

/// The files directly in `directory`, none when it does not exist.
fn files_in(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect()
}

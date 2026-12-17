//! The changes of a working tree: what Git reports with `status`, plus the
//! line counts of each change.
//!
//! Every command goes through [`OpenedRepository::git`] (guard, no network,
//! no hooks, `GIT_OPTIONAL_LOCKS=0`):
//! - `status --porcelain=v2` lists the changes without writing the index;
//! - counts come from the plumbing commands `diff-index --cached` (index
//!   against HEAD) and `diff-files` (working tree against index). `git diff`
//!   is never used: it rewrites the index and fires hooks.
//!
//! Nothing in the repository is written, with one accepted exception
//! (decision D1). When the user's system or global configuration registers
//! Git LFS, its filter runs on the tracked files that Git has to read again,
//! and Git LFS may then write under `.git/lfs/` (objects, temporary files) and
//! add `lfs.repositoryformatversion` to `.git/config` when the key is missing.
//! The settings that would let a repository make Git LFS run a command or
//! write anywhere else are refused by the guard (see `config_guard`).
//!
//! Disk usage of that exception. Git reads a tracked file again at every read
//! while its metadata differs from the index, which Commitly never refreshes,
//! so Git LFS cleans it again each time:
//! - every such pointer file leaves a few empty files in `.git/lfs/tmp/`, and
//!   a read stopped at its time limit can leave a partly written one. Git LFS
//!   deletes the files there that are more than an hour old each time it runs
//!   in the repository, for Commitly's reads as for the user's own Git
//!   commands (a behaviour of Git LFS that its documentation does not
//!   describe: the `git_lfs` tests check it). Git LFS has no documented
//!   setting to avoid these files, and
//!   Commitly never deletes them itself: they could belong to another Git LFS
//!   process;
//! - every new version of a large file is stored once in `.git/lfs/objects/`,
//!   as `git status` would do. `git lfs prune` reclaims that space; Commitly
//!   never runs it.
//!
//! Submodules (decision D2): with `--ignore-submodules=dirty`, Git never reads
//! a submodule's working tree and never runs anything the submodule declares
//! (filters, hooks or any other setting). To tell whether the commit checked
//! out in the submodule differs from the recorded one, it still reads the
//! submodule's metadata: its `.git` file or folder, `HEAD`, the ref `HEAD`
//! points to, and the repository-format settings of its `config` file. Only
//! that change of commit is reported.

use std::collections::HashMap;
use std::time::Duration;

use serde::Serialize;

pub use super::porcelain::LineStats;
use super::porcelain::{self, ParsedEntry};
use super::repo_path::RepoPath;
use super::repository::{OpenedRepository, RepositoryInfo};
use super::runner::{Git, DEFAULT_MAX_STDOUT, DEFAULT_TIMEOUT};
use crate::error::{AppError, AppResult};

/// Most entries sent to the interface. The total is always reported.
pub const MAX_ENTRIES: usize = 10_000;

/// Options that make every diff plumbing command safe and keep Git out of
/// submodules (see the module documentation). Never call a diff command
/// without them.
const DIFF_SAFETY: [&str; 3] = [
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
];

#[derive(Debug, Clone, Copy)]
pub struct StatusLimits {
    pub max_entries: usize,
    /// Cap on the output of each Git command.
    pub max_output: usize,
    /// Timeout of each Git command.
    pub timeout: Duration,
}

impl Default for StatusLimits {
    fn default() -> Self {
        Self {
            max_entries: MAX_ENTRIES,
            max_output: DEFAULT_MAX_STDOUT,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub repository: RepositoryInfo,
    pub status: RepositoryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryStatus {
    pub branch: BranchStatus,
    /// Conflicts first, then other tracked files, then untracked ones.
    pub entries: Vec<ChangeEntry>,
    /// Number of entries before the list was cut at the limit.
    pub total_entries: usize,
    /// Untracked directories are listed as single entries, without their
    /// contents (the full list was too large or too slow).
    pub untracked_collapsed: bool,
    /// False when the line counts could not be computed; the list is complete.
    pub counts_available: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchStatus {
    /// `None` before the first commit.
    pub commit: Option<String>,
    /// `None` when HEAD is detached.
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: Option<u64>,
    pub behind: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeEntry {
    /// Opaque and stable: identifies the entry across refreshes. Unique in a
    /// status, even when a path is both tracked and untracked (after
    /// `git rm --cached`).
    pub id: String,
    /// Path for display (see `repo_path::escape`).
    pub path: String,
    /// Previous path of a renamed or copied file.
    pub original_path: Option<String>,
    /// The path or the previous path contains escaped characters.
    pub has_escaped_characters: bool,
    pub kind: EntryKind,
    /// Change between HEAD and the index.
    pub staged: Option<ChangeType>,
    /// Change between the index and the working tree.
    pub unstaged: Option<ChangeType>,
    pub conflict: Option<ConflictType>,
    pub submodule: Option<SubmoduleState>,
    pub file_type: Option<FileType>,
    /// Similarity of a rename or copy, in percent.
    pub similarity: Option<u8>,
    pub staged_stats: Option<LineStats>,
    pub unstaged_stats: Option<LineStats>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Tracked,
    Conflicted,
    Untracked,
    /// An untracked directory listed without its contents: a nested
    /// repository, or any directory when `untracked_collapsed` is set.
    UntrackedDirectory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeType {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictType {
    BothDeleted,
    AddedByUs,
    DeletedByThem,
    AddedByThem,
    DeletedByUs,
    BothAdded,
    BothModified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmoduleState {
    pub commit_changed: bool,
    pub tracked_changes: bool,
    pub untracked_changes: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileType {
    File,
    Executable,
    Symlink,
    Submodule,
}

/// Reads the changes of `opened`. The caller has just revalidated it.
pub fn read(opened: &OpenedRepository, limits: &StatusLimits) -> AppResult<RepositoryStatus> {
    // `run` returns only once Git and everything it started are stopped and
    // reaped, so the fallback never overlaps the first attempt.
    let (stdout, untracked_collapsed) = match status_command(opened, limits, "all").run() {
        Ok(output) => (output.stdout, false),
        Err(AppError::OutputTooLarge(_) | AppError::GitTimeout(_)) => {
            (status_command(opened, limits, "normal").run()?.stdout, true)
        }
        Err(error) => return Err(error),
    };
    let parsed = porcelain::parse_status(&stdout)?;
    let total_entries = parsed.entries.len();
    let entries = prioritize(parsed.entries, limits.max_entries);

    let counts = read_counts(opened, limits, parsed.branch.commit.as_deref());
    let counts_available = counts.is_some();
    let (staged_counts, unstaged_counts) = counts.unwrap_or_default();

    Ok(RepositoryStatus {
        branch: parsed.branch,
        entries: entries
            .into_iter()
            .map(|entry| to_change_entry(entry, &staged_counts, &unstaged_counts))
            .collect(),
        total_entries,
        untracked_collapsed,
        counts_available,
    })
}

fn status_command(opened: &OpenedRepository, limits: &StatusLimits, untracked: &str) -> Git {
    opened
        .git()
        .args([
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--ahead-behind",
            "--find-renames",
            "--ignore-submodules=dirty",
        ])
        .arg(format!("--untracked-files={untracked}"))
        .timeout(limits.timeout)
        .max_stdout(limits.max_output)
}

/// The two count commands. Both carry [`DIFF_SAFETY`].
enum Counts<'a> {
    /// Index against `base` (a commit, or the empty tree before the first one).
    Staged { base: &'a str },
    /// Working tree against index.
    Unstaged,
}

fn diff_command(opened: &OpenedRepository, limits: &StatusLimits, counts: Counts<'_>) -> Git {
    let git = opened
        .git()
        .timeout(limits.timeout)
        .max_stdout(limits.max_output);
    match counts {
        Counts::Staged { base } => git
            .args([
                "diff-index",
                "--cached",
                "--numstat",
                "-z",
                "--find-renames",
            ])
            .args(DIFF_SAFETY)
            .args([base, "--"]),
        Counts::Unstaged => git
            .args(["diff-files", "--numstat", "-z"])
            .args(DIFF_SAFETY),
    }
}

type CountMap = HashMap<RepoPath, LineStats>;

/// Line counts are optional: any failure (timeout, output too large, an
/// object missing from a partial clone) leaves the list without counts.
fn read_counts(
    opened: &OpenedRepository,
    limits: &StatusLimits,
    head: Option<&str>,
) -> Option<(CountMap, CountMap)> {
    let base = match head {
        Some(commit) => commit.to_owned(),
        None => empty_tree(opened, limits).ok()?,
    };
    let staged = diff_command(opened, limits, Counts::Staged { base: &base })
        .run()
        .ok()?;
    let unstaged = diff_command(opened, limits, Counts::Unstaged).run().ok()?;
    Some((
        porcelain::parse_numstat(&staged.stdout).ok()?,
        porcelain::parse_numstat(&unstaged.stdout).ok()?,
    ))
}

/// ID of the empty tree in this repository's hash algorithm. `hash-object`
/// without `-w` only computes it: nothing is written.
fn empty_tree(opened: &OpenedRepository, limits: &StatusLimits) -> AppResult<String> {
    let tree = opened
        .git()
        .args(["hash-object", "-t", "tree", "--stdin"])
        .stdin(Vec::new())
        .timeout(limits.timeout)
        .run()?
        .stdout_trimmed()?;
    if porcelain::is_object_id(tree.as_bytes()) {
        Ok(tree)
    } else {
        Err(AppError::GitFailed(format!(
            "unexpected empty tree ID {tree:?}"
        )))
    }
}

/// Keeps conflicts first, then tracked files, then untracked ones, each in
/// Git's order, and cuts the list at `max`.
fn prioritize(entries: Vec<ParsedEntry>, max: usize) -> Vec<ParsedEntry> {
    let rank = |entry: &ParsedEntry| match entry.kind {
        EntryKind::Conflicted => 0,
        EntryKind::Tracked => 1,
        EntryKind::Untracked | EntryKind::UntrackedDirectory => 2,
    };
    let mut entries = entries;
    // Stable: keeps Git's order inside each rank.
    entries.sort_by_key(rank);
    entries.truncate(max);
    entries
}

fn to_change_entry(entry: ParsedEntry, staged: &CountMap, unstaged: &CountMap) -> ChangeEntry {
    let (path, path_escaped) = entry.path.display();
    let original = entry.original.as_ref().map(RepoPath::display);
    let original_escaped = original.as_ref().is_some_and(|(_, escaped)| *escaped);
    let counted = entry.kind == EntryKind::Tracked;
    let scope = match entry.kind {
        EntryKind::Tracked | EntryKind::Conflicted => "t",
        EntryKind::Untracked | EntryKind::UntrackedDirectory => "u",
    };
    ChangeEntry {
        id: format!("{scope}:{}", entry.path.id()),
        path,
        original_path: original.map(|(text, _)| text),
        has_escaped_characters: path_escaped || original_escaped,
        kind: entry.kind,
        staged: entry.staged,
        unstaged: entry.unstaged,
        conflict: entry.conflict,
        submodule: entry.submodule,
        file_type: entry.file_type,
        similarity: entry.similarity,
        staged_stats: (counted && entry.staged.is_some())
            .then(|| staged.get(&entry.path).copied())
            .flatten(),
        unstaged_stats: (counted && entry.unstaged.is_some())
            .then(|| unstaged.get(&entry.path).copied())
            .flatten(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: EntryKind, path: &str) -> ParsedEntry {
        ParsedEntry {
            kind,
            path: RepoPath::from_git(path.as_bytes(), true).unwrap(),
            original: None,
            staged: None,
            unstaged: Some(ChangeType::Modified),
            conflict: None,
            submodule: None,
            file_type: None,
            similarity: None,
        }
    }

    #[test]
    fn keeps_conflicts_then_tracked_then_untracked() {
        let entries = vec![
            entry(EntryKind::Untracked, "u1"),
            entry(EntryKind::Tracked, "t1"),
            entry(EntryKind::Conflicted, "c1"),
            entry(EntryKind::Tracked, "t2"),
            entry(EntryKind::UntrackedDirectory, "d/"),
        ];
        let kept = prioritize(entries, 3);
        let paths: Vec<_> = kept.iter().map(|e| e.path.display().0).collect();
        assert_eq!(paths, ["c1", "t1", "t2"]);
    }

    #[test]
    fn every_diff_command_is_safe() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let output = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(output.status.success());
        let opened = super::super::repository::open_repository(root.to_str().unwrap()).unwrap();
        let limits = StatusLimits::default();
        for counts in [Counts::Staged { base: "HEAD" }, Counts::Unstaged] {
            let args = diff_command(&opened, &limits, counts).argv_for_tests();
            for required in DIFF_SAFETY {
                assert!(args.iter().any(|arg| arg == required), "{args:?}");
            }
            assert!(
                args.iter()
                    .any(|arg| arg == "diff-index" || arg == "diff-files"),
                "{args:?}"
            );
            assert!(!args.iter().any(|arg| arg == "diff"), "{args:?}");
        }
        let status = status_command(&opened, &limits, "all").argv_for_tests();
        assert!(status.iter().any(|arg| arg == "--ignore-submodules=dirty"));
    }
}

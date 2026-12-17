//! Strict parsers for `git status --porcelain=v2 -z` and `--numstat -z`.
//!
//! Anything unexpected (unknown record, wrong field, malformed path) rejects
//! the whole output instead of being skipped: a partial or misread status
//! would show the user something other than what Git reported.

use std::collections::HashMap;

use serde::Serialize;

use super::repo_path::{escape, RepoPath};
use super::status::{BranchStatus, ChangeType, ConflictType, EntryKind, FileType, SubmoduleState};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LineStats {
    Text { added: u64, deleted: u64 },
    Binary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedEntry {
    pub kind: EntryKind,
    pub path: RepoPath,
    pub original: Option<RepoPath>,
    pub staged: Option<ChangeType>,
    pub unstaged: Option<ChangeType>,
    pub conflict: Option<ConflictType>,
    pub submodule: Option<SubmoduleState>,
    pub file_type: Option<FileType>,
    pub similarity: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedStatus {
    pub branch: BranchStatus,
    pub entries: Vec<ParsedEntry>,
}

fn unexpected(what: &str, record: &[u8]) -> AppError {
    let shown: Vec<u8> = record.iter().copied().take(200).collect();
    AppError::GitFailed(format!(
        "unexpected {what} in Git output: {}",
        escape(&shown).0
    ))
}

pub(crate) fn parse_status(stdout: &[u8]) -> AppResult<ParsedStatus> {
    let mut branch = BranchStatus::default();
    let mut entries = Vec::new();
    let mut records = nul_records(stdout)?.into_iter();
    while let Some(record) = records.next() {
        match record.first() {
            Some(b'#') => parse_header(record, &mut branch)?,
            Some(b'1') => entries.push(parse_ordinary(record)?),
            Some(b'2') => {
                let original = records
                    .next()
                    .ok_or_else(|| unexpected("rename without its original path", record))?;
                entries.push(parse_renamed(record, original)?);
            }
            Some(b'u') => entries.push(parse_unmerged(record)?),
            Some(b'?') => entries.push(parse_untracked(record)?),
            _ => return Err(unexpected("record", record)),
        }
    }
    Ok(ParsedStatus { branch, entries })
}

/// Splits NUL-terminated records. The output must end with a NUL (or be empty).
fn nul_records(stdout: &[u8]) -> AppResult<Vec<&[u8]>> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let body = stdout
        .strip_suffix(&[0])
        .ok_or_else(|| unexpected("unterminated record", stdout))?;
    let records: Vec<&[u8]> = body.split(|&byte| byte == 0).collect();
    if let Some(empty) = records.iter().find(|record| record.is_empty()) {
        return Err(unexpected("empty record", empty));
    }
    Ok(records)
}

fn parse_header(record: &[u8], branch: &mut BranchStatus) -> AppResult<()> {
    let Some(rest) = record.strip_prefix(b"# ") else {
        return Err(unexpected("header", record));
    };
    let (key, value) = split_once(rest, b' ').ok_or_else(|| unexpected("header", record))?;
    match key {
        b"branch.oid" => {
            branch.commit = match value {
                b"(initial)" => None,
                oid if is_object_id(oid) => Some(text(oid)),
                _ => return Err(unexpected("commit ID", record)),
            }
        }
        b"branch.head" => {
            branch.head = (value != b"(detached)").then(|| escape(value).0);
        }
        b"branch.upstream" => branch.upstream = Some(escape(value).0),
        b"branch.ab" => {
            let (ahead, behind) =
                split_once(value, b' ').ok_or_else(|| unexpected("ahead/behind", record))?;
            branch.ahead = Some(counter(ahead.strip_prefix(b"+"), record)?);
            branch.behind = Some(counter(behind.strip_prefix(b"-"), record)?);
        }
        // Other headers (for example stash counts) are informational.
        _ => {}
    }
    Ok(())
}

fn counter(digits: Option<&[u8]>, record: &[u8]) -> AppResult<u64> {
    digits
        .filter(|digits| !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
        .and_then(|digits| text(digits).parse().ok())
        .ok_or_else(|| unexpected("counter", record))
}

/// `1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>`
fn parse_ordinary(record: &[u8]) -> AppResult<ParsedEntry> {
    let fields = fields(record, 9)?;
    let (staged, unstaged) = changes(fields[1], record)?;
    let submodule = submodule(fields[2], record)?;
    let modes = [
        mode(fields[3], record)?,
        mode(fields[4], record)?,
        mode(fields[5], record)?,
    ];
    object_id(fields[6], record)?;
    object_id(fields[7], record)?;
    Ok(ParsedEntry {
        kind: EntryKind::Tracked,
        path: RepoPath::from_git(fields[8], false)?,
        original: None,
        staged,
        unstaged,
        conflict: None,
        submodule,
        file_type: file_type(&modes),
        similarity: None,
    })
}

/// `2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path>` then `<origPath>`
fn parse_renamed(record: &[u8], original: &[u8]) -> AppResult<ParsedEntry> {
    let fields = fields(record, 10)?;
    let (staged, unstaged) = changes(fields[1], record)?;
    let submodule = submodule(fields[2], record)?;
    let modes = [
        mode(fields[3], record)?,
        mode(fields[4], record)?,
        mode(fields[5], record)?,
    ];
    object_id(fields[6], record)?;
    object_id(fields[7], record)?;
    let similarity = score(fields[8], record)?;
    if !matches!(staged, Some(ChangeType::Renamed | ChangeType::Copied))
        && !matches!(unstaged, Some(ChangeType::Renamed | ChangeType::Copied))
    {
        return Err(unexpected("rename status", record));
    }
    Ok(ParsedEntry {
        kind: EntryKind::Tracked,
        path: RepoPath::from_git(fields[9], false)?,
        original: Some(RepoPath::from_git(original, false)?),
        staged,
        unstaged,
        conflict: None,
        submodule,
        file_type: file_type(&modes),
        similarity: Some(similarity),
    })
}

/// `u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>`
fn parse_unmerged(record: &[u8]) -> AppResult<ParsedEntry> {
    let fields = fields(record, 11)?;
    let conflict = match fields[1] {
        b"DD" => ConflictType::BothDeleted,
        b"AU" => ConflictType::AddedByUs,
        b"UD" => ConflictType::DeletedByThem,
        b"UA" => ConflictType::AddedByThem,
        b"DU" => ConflictType::DeletedByUs,
        b"AA" => ConflictType::BothAdded,
        b"UU" => ConflictType::BothModified,
        _ => return Err(unexpected("conflict status", record)),
    };
    let submodule = submodule(fields[2], record)?;
    let modes = [
        mode(fields[3], record)?,
        mode(fields[4], record)?,
        mode(fields[5], record)?,
        mode(fields[6], record)?,
    ];
    for oid in &fields[7..10] {
        object_id(oid, record)?;
    }
    Ok(ParsedEntry {
        kind: EntryKind::Conflicted,
        path: RepoPath::from_git(fields[10], false)?,
        original: None,
        staged: None,
        unstaged: None,
        conflict: Some(conflict),
        submodule,
        file_type: file_type(&modes),
        similarity: None,
    })
}

/// `? <path>`; a trailing `/` marks a directory listed without its contents.
fn parse_untracked(record: &[u8]) -> AppResult<ParsedEntry> {
    let raw = record
        .strip_prefix(b"? ")
        .ok_or_else(|| unexpected("untracked record", record))?;
    let path = RepoPath::from_git(raw, true)?;
    Ok(ParsedEntry {
        kind: if path.is_directory() {
            EntryKind::UntrackedDirectory
        } else {
            EntryKind::Untracked
        },
        path,
        original: None,
        staged: None,
        unstaged: None,
        conflict: None,
        submodule: None,
        file_type: None,
        similarity: None,
    })
}

/// Splits `count` space-separated fields; the last one (a path) keeps its spaces.
fn fields(record: &[u8], count: usize) -> AppResult<Vec<&[u8]>> {
    let fields: Vec<&[u8]> = record.splitn(count, |&byte| byte == b' ').collect();
    if fields.len() != count || fields[..count - 1].iter().any(|field| field.is_empty()) {
        return Err(unexpected("number of fields", record));
    }
    Ok(fields)
}

fn changes(xy: &[u8], record: &[u8]) -> AppResult<(Option<ChangeType>, Option<ChangeType>)> {
    let [x, y] = xy else {
        return Err(unexpected("status letters", record));
    };
    let change = |letter: u8| -> AppResult<Option<ChangeType>> {
        Ok(match letter {
            b'.' => None,
            b'A' => Some(ChangeType::Added),
            b'M' => Some(ChangeType::Modified),
            b'D' => Some(ChangeType::Deleted),
            b'R' => Some(ChangeType::Renamed),
            b'C' => Some(ChangeType::Copied),
            b'T' => Some(ChangeType::TypeChanged),
            _ => return Err(unexpected("status letter", record)),
        })
    };
    let (staged, unstaged) = (change(*x)?, change(*y)?);
    if staged.is_none() && unstaged.is_none() {
        return Err(unexpected("unchanged entry", record));
    }
    Ok((staged, unstaged))
}

fn submodule(field: &[u8], record: &[u8]) -> AppResult<Option<SubmoduleState>> {
    match field {
        b"N..." => Ok(None),
        [b'S', commit, tracked, untracked]
            if matches!(commit, b'C' | b'.')
                && matches!(tracked, b'M' | b'.')
                && matches!(untracked, b'U' | b'.') =>
        {
            Ok(Some(SubmoduleState {
                commit_changed: *commit == b'C',
                tracked_changes: *tracked == b'M',
                untracked_changes: *untracked == b'U',
            }))
        }
        _ => Err(unexpected("submodule state", record)),
    }
}

fn mode(field: &[u8], record: &[u8]) -> AppResult<u32> {
    if field.len() != 6 || !field.iter().all(|byte| (b'0'..=b'7').contains(byte)) {
        return Err(unexpected("file mode", record));
    }
    let mode = u32::from_str_radix(&text(field), 8).map_err(|_| unexpected("file mode", record))?;
    if mode == 0 || mode_type(mode).is_some() {
        Ok(mode)
    } else {
        Err(unexpected("file mode", record))
    }
}

fn mode_type(mode: u32) -> Option<FileType> {
    match mode {
        0o120000 => Some(FileType::Symlink),
        0o160000 => Some(FileType::Submodule),
        mode if mode & 0o170000 == 0o100000 => Some(if mode & 0o111 != 0 {
            FileType::Executable
        } else {
            FileType::File
        }),
        _ => None,
    }
}

/// The type of the most recent version: working tree, then index, then HEAD.
fn file_type(modes: &[u32]) -> Option<FileType> {
    modes
        .iter()
        .rev()
        .find(|&&mode| mode != 0)
        .and_then(|&mode| mode_type(mode))
}

fn object_id(field: &[u8], record: &[u8]) -> AppResult<()> {
    if is_object_id(field) {
        Ok(())
    } else {
        Err(unexpected("object ID", record))
    }
}

/// A SHA-1 or SHA-256 object ID in lowercase hexadecimal.
pub(crate) fn is_object_id(field: &[u8]) -> bool {
    matches!(field.len(), 40 | 64)
        && field
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

fn score(field: &[u8], record: &[u8]) -> AppResult<u8> {
    match field {
        [b'R' | b'C', digits @ ..]
            if (1..=3).contains(&digits.len()) && digits.iter().all(u8::is_ascii_digit) =>
        {
            text(digits)
                .parse::<u8>()
                .ok()
                .filter(|score| *score <= 100)
                .ok_or_else(|| unexpected("similarity score", record))
        }
        _ => Err(unexpected("similarity score", record)),
    }
}

fn split_once(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let index = bytes.iter().position(|&byte| byte == separator)?;
    Some((&bytes[..index], &bytes[index + 1..]))
}

/// ASCII fields (digits, IDs) as text.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Parses `diff-index` / `diff-files` `--numstat -z` output, keyed by the
/// (new) path. Renames use the form `added TAB deleted TAB NUL old NUL new NUL`.
pub(crate) fn parse_numstat(stdout: &[u8]) -> AppResult<HashMap<RepoPath, LineStats>> {
    let mut counts = HashMap::new();
    if stdout.is_empty() {
        return Ok(counts);
    }
    let body = stdout
        .strip_suffix(&[0])
        .ok_or_else(|| unexpected("unterminated numstat record", stdout))?;
    let mut records = body.split(|&byte| byte == 0);
    while let Some(record) = records.next() {
        let mut parts = record.splitn(3, |&byte| byte == b'\t');
        let (Some(added), Some(deleted), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(unexpected("numstat record", record));
        };
        let stats = match (added, deleted) {
            (b"-", b"-") => LineStats::Binary,
            _ => LineStats::Text {
                added: counter(Some(added), record)?,
                deleted: counter(Some(deleted), record)?,
            },
        };
        let path = if path.is_empty() {
            // Rename or copy: the old path, then the new one.
            let _old = records
                .next()
                .ok_or_else(|| unexpected("numstat rename", record))?;
            records
                .next()
                .ok_or_else(|| unexpected("numstat rename", record))?
        } else {
            path
        };
        counts.insert(RepoPath::from_git(path, false)?, stats);
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H0: &str = "0000000000000000000000000000000000000000";
    const H1: &str = "4bcfe98e640c8284511312660fb8709b0afa888e";

    fn status(records: &[&[u8]]) -> AppResult<ParsedStatus> {
        let mut out = Vec::new();
        for record in records {
            out.extend_from_slice(record);
            out.push(0);
        }
        parse_status(&out)
    }

    fn ordinary(xy: &str, path: &str) -> Vec<u8> {
        format!("1 {xy} N... 100644 100644 100644 {H1} {H1} {path}").into_bytes()
    }

    fn one(records: &[&[u8]]) -> ParsedEntry {
        let parsed = status(records).unwrap();
        assert_eq!(parsed.entries.len(), 1);
        parsed.entries.into_iter().next().unwrap()
    }

    #[test]
    fn parses_branch_headers() {
        let parsed = status(&[
            format!("# branch.oid {H1}").as_bytes(),
            b"# branch.head feature/\xffx",
            b"# branch.upstream origin/main",
            b"# branch.ab +3 -12",
            b"# stash 2",
        ])
        .unwrap();
        assert_eq!(
            parsed.branch,
            BranchStatus {
                commit: Some(H1.into()),
                head: Some("feature/\\xFFx".into()),
                upstream: Some("origin/main".into()),
                ahead: Some(3),
                behind: Some(12),
            }
        );
        let parsed = status(&[b"# branch.oid (initial)", b"# branch.head (detached)"]).unwrap();
        assert_eq!(parsed.branch.commit, None);
        assert_eq!(parsed.branch.head, None);
        assert_eq!(parse_status(b"").unwrap().entries, vec![]);
    }

    #[test]
    fn parses_every_change_letter() {
        let cases = [
            (".M", None, Some(ChangeType::Modified)),
            ("M.", Some(ChangeType::Modified), None),
            ("MM", Some(ChangeType::Modified), Some(ChangeType::Modified)),
            ("A.", Some(ChangeType::Added), None),
            ("AM", Some(ChangeType::Added), Some(ChangeType::Modified)),
            ("AD", Some(ChangeType::Added), Some(ChangeType::Deleted)),
            (".A", None, Some(ChangeType::Added)),
            ("D.", Some(ChangeType::Deleted), None),
            (".D", None, Some(ChangeType::Deleted)),
            (".T", None, Some(ChangeType::TypeChanged)),
            ("T.", Some(ChangeType::TypeChanged), None),
        ];
        for (xy, staged, unstaged) in cases {
            let entry = one(&[&ordinary(xy, "a.txt")]);
            assert_eq!((entry.staged, entry.unstaged), (staged, unstaged), "{xy}");
            assert_eq!(entry.kind, EntryKind::Tracked);
        }
    }

    #[test]
    fn keeps_spaces_in_paths() {
        let entry = one(&[&ordinary(".M", " a  b .txt")]);
        assert_eq!(entry.path.as_bytes(), b" a  b .txt");
    }

    #[test]
    fn parses_renames_and_copies() {
        let renamed = format!("2 R. N... 100644 100644 100644 {H1} {H1} R087 new name.txt");
        let entry = one(&[renamed.as_bytes(), b"old name.txt"]);
        assert_eq!(entry.staged, Some(ChangeType::Renamed));
        assert_eq!(entry.similarity, Some(87));
        assert_eq!(entry.path.as_bytes(), b"new name.txt");
        assert_eq!(entry.original.unwrap().as_bytes(), b"old name.txt");

        let copied = format!("2 C. N... 100644 100644 100644 {H1} {H1} C100 copy");
        assert_eq!(
            one(&[copied.as_bytes(), b"source"]).staged,
            Some(ChangeType::Copied)
        );
    }

    #[test]
    fn parses_every_conflict() {
        for (xy, conflict) in [
            ("DD", ConflictType::BothDeleted),
            ("AU", ConflictType::AddedByUs),
            ("UD", ConflictType::DeletedByThem),
            ("UA", ConflictType::AddedByThem),
            ("DU", ConflictType::DeletedByUs),
            ("AA", ConflictType::BothAdded),
            ("UU", ConflictType::BothModified),
        ] {
            let record = format!("u {xy} N... 100644 100644 100644 100644 {H1} {H1} {H1} c.txt");
            let entry = one(&[record.as_bytes()]);
            assert_eq!(entry.kind, EntryKind::Conflicted);
            assert_eq!(entry.conflict, Some(conflict));
        }
    }

    #[test]
    fn parses_untracked_files_and_directories() {
        assert_eq!(one(&[b"? new.txt"]).kind, EntryKind::Untracked);
        assert_eq!(one(&[b"? nested/"]).kind, EntryKind::UntrackedDirectory);
    }

    #[test]
    fn reads_submodules_and_file_types() {
        let record = format!("1 .M SC.. 160000 160000 160000 {H1} {H1} lib");
        let entry = one(&[record.as_bytes()]);
        assert_eq!(entry.file_type, Some(FileType::Submodule));
        assert_eq!(
            entry.submodule,
            Some(SubmoduleState {
                commit_changed: true,
                tracked_changes: false,
                untracked_changes: false,
            })
        );

        let symlink = format!("1 .T N... 100644 100644 120000 {H1} {H1} link");
        assert_eq!(
            one(&[symlink.as_bytes()]).file_type,
            Some(FileType::Symlink)
        );
        let deleted = format!("1 D. N... 100755 000000 000000 {H1} {H0} tool.sh");
        assert_eq!(
            one(&[deleted.as_bytes()]).file_type,
            Some(FileType::Executable)
        );
    }

    #[test]
    fn rejects_malformed_output() {
        let bad: Vec<Vec<u8>> = vec![
            b"x unknown".to_vec(),
            b"! ignored.txt".to_vec(),
            b"1 .M N... 100644 100644".to_vec(),
            format!("1 .Z N... 100644 100644 100644 {H1} {H1} a").into_bytes(),
            format!("1 .. N... 100644 100644 100644 {H1} {H1} a").into_bytes(),
            format!("1 .M N.x. 100644 100644 100644 {H1} {H1} a").into_bytes(),
            format!("1 .M N... 100644 100644 100999 {H1} {H1} a").into_bytes(),
            format!("1 .M N... 100644 100644 040000 {H1} {H1} a").into_bytes(),
            format!("1 .M N... 100644 100644 100644 {H1} zz {H1} a").into_bytes(),
            format!("1 .M N... 100644 100644 100644 {H1} {H1} ../escape").into_bytes(),
            format!("1 .M N... 100644 100644 100644 {H1} {H1} /abs").into_bytes(),
            format!("u XY N... 100644 100644 100644 100644 {H1} {H1} {H1} c").into_bytes(),
            b"? ".to_vec(),
            b"? a/../b".to_vec(),
            b"# branch.oid nothex".to_vec(),
            b"# branch.ab 3 12".to_vec(),
        ];
        for record in &bad {
            assert!(
                status(&[record]).is_err(),
                "{}",
                String::from_utf8_lossy(record)
            );
        }
        // A rename without its original path, an unterminated or empty record.
        let renamed = format!("2 R. N... 100644 100644 100644 {H1} {H1} R100 new");
        assert!(status(&[renamed.as_bytes()]).is_err());
        let bad_score = format!("2 R. N... 100644 100644 100644 {H1} {H1} R101 new");
        assert!(status(&[bad_score.as_bytes(), b"old"]).is_err());
        assert!(parse_status(b"? a.txt").is_err());
        assert!(parse_status(b"? a.txt\0\0? b.txt\0").is_err());
    }

    #[test]
    fn parses_numstat() {
        let counts =
            parse_numstat(b"3\t1\ta.txt\0-\t-\timage.png\x000\t0\t\0old.txt\0new.txt\0").unwrap();
        let get = |path: &[u8]| counts[&RepoPath::from_git(path, false).unwrap()];
        assert_eq!(
            get(b"a.txt"),
            LineStats::Text {
                added: 3,
                deleted: 1
            }
        );
        assert_eq!(get(b"image.png"), LineStats::Binary);
        assert_eq!(
            get(b"new.txt"),
            LineStats::Text {
                added: 0,
                deleted: 0
            }
        );
        assert_eq!(counts.len(), 3);
        assert!(parse_numstat(b"").unwrap().is_empty());
    }

    #[test]
    fn rejects_malformed_numstat() {
        for bad in [
            &b"3\t1\ta.txt"[..],
            b"x\t1\ta.txt\0",
            b"3\ta.txt\0",
            b"0\t0\t\0old\0",
            b"-\t1\ta\0",
            b"1\t1\t../a\0",
        ] {
            assert!(parse_numstat(bad).is_err(), "{bad:?}");
        }
    }
}

//! Unusual file names: listed exactly, matched with their line counts, and
//! shown so that no name can pass for another.

mod common;

use commitly_lib::git::status::{ChangeEntry, ChangeType, EntryKind, LineStats, RepositoryStatus};
use commitly_lib::session::RepositorySession;
use common::TempRepo;

struct Name {
    /// The file name as bytes on disk.
    raw: Vec<u8>,
    /// How Commitly must show it.
    display: String,
    escaped: bool,
}

fn name(raw: &str, display: &str, escaped: bool) -> Name {
    Name {
        raw: raw.as_bytes().to_vec(),
        display: display.to_owned(),
        escaped,
    }
}

/// Names every platform accepts.
fn names() -> Vec<Name> {
    let mut names = vec![
        name("-rf --force.txt", "-rf --force.txt", false),
        name(" spaced  name.txt", " spaced  name.txt", false),
        name("ünïcödé 文件 📄.txt", "ünïcödé 文件 📄.txt", false),
        name("café-composed.txt", "café-composed.txt", false),
        // Right-to-left override: would show as "evilexe.txt".
        name("evil\u{202E}txt.exe", "evil\\u{202E}txt.exe", true),
        name("zero\u{200B}width.txt", "zero\\u{200B}width.txt", true),
    ];
    // macOS Git reports decomposed names in composed form.
    if !cfg!(target_os = "macos") {
        names.push(name(
            "cafe\u{301}-decomposed.txt",
            "cafe\u{301}-decomposed.txt",
            false,
        ));
    }
    if cfg!(unix) {
        names.extend([
            name("new\nline.txt", "new\\nline.txt", true),
            name("tab\tname.txt", "tab\\tname.txt", true),
            name("carriage\rreturn.txt", "carriage\\rreturn.txt", true),
            name("escape\u{1b}[31m.txt", "escape\\u{1B}[31m.txt", true),
            name("quote\"s 'single'.txt", "quote\"s 'single'.txt", false),
            name("back\\slash.txt", "back\\\\slash.txt", true),
            name("star*question?.txt", "star*question?.txt", false),
            name(":(exclude)magic.txt", ":(exclude)magic.txt", false),
        ]);
    }
    // Linux file systems accept names that are not UTF-8.
    if cfg!(target_os = "linux") {
        names.push(Name {
            raw: b"latin1-caf\xe9.txt".to_vec(),
            display: "latin1-caf\\xE9.txt".to_owned(),
            escaped: true,
        });
    }
    names
}

fn write(repo: &TempRepo, raw: &[u8], content: &str) {
    #[cfg(unix)]
    let file_name = {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(raw).to_owned()
    };
    #[cfg(not(unix))]
    let file_name = std::ffi::OsString::from(String::from_utf8(raw.to_vec()).unwrap());
    std::fs::write(repo.root.join(file_name), content).unwrap();
}

fn hex(raw: &[u8]) -> String {
    raw.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn read(repo: &TempRepo) -> RepositoryStatus {
    let session = RepositorySession::new();
    session.open(repo.path_str()).unwrap();
    session.read_status().unwrap().status
}

fn find<'a>(status: &'a RepositoryStatus, display: &str, kind: EntryKind) -> &'a ChangeEntry {
    status
        .entries
        .iter()
        .find(|entry| entry.path == display && entry.kind == kind)
        .unwrap_or_else(|| panic!("{display:?} not listed: {:#?}", status.entries))
}

#[test]
fn lists_untracked_names_exactly() {
    let repo = TempRepo::init("main");
    let names = names();
    for name in &names {
        write(&repo, &name.raw, "x\n");
    }

    let status = read(&repo);
    assert_eq!(status.entries.len(), names.len(), "{:#?}", status.entries);
    for name in &names {
        let entry = find(&status, &name.display, EntryKind::Untracked);
        assert_eq!(
            entry.has_escaped_characters, name.escaped,
            "{}",
            name.display
        );
        if !cfg!(target_os = "macos") {
            assert_eq!(entry.id, format!("u:{}", hex(&name.raw)));
        }
    }
}

#[test]
fn matches_line_counts_and_renames_of_unusual_names() {
    let repo = TempRepo::init("main");
    let names = names();
    for name in &names {
        write(&repo, &name.raw, "before\n");
    }
    repo.commit_all("init");
    for name in &names {
        write(&repo, &name.raw, "after\nmore\n");
    }

    let status = read(&repo);
    assert!(status.counts_available);
    assert_eq!(status.entries.len(), names.len());
    for name in &names {
        let entry = find(&status, &name.display, EntryKind::Tracked);
        assert_eq!(
            entry.unstaged,
            Some(ChangeType::Modified),
            "{}",
            name.display
        );
        assert_eq!(
            entry.unstaged_stats,
            Some(LineStats::Text {
                added: 2,
                deleted: 1
            }),
            "{}",
            name.display
        );
    }

    // A rename keeps the previous name, escaped the same way.
    repo.commit_all("after");
    repo.git(&["mv", "--", "evil\u{202E}txt.exe", "-renamed \u{5d0}.txt"]);
    let status = read(&repo);
    let renamed = find(&status, "-renamed \u{5d0}.txt", EntryKind::Tracked);
    assert_eq!(renamed.staged, Some(ChangeType::Renamed));
    assert_eq!(
        renamed.original_path.as_deref(),
        Some("evil\\u{202E}txt.exe")
    );
    assert!(renamed.has_escaped_characters);
    assert_eq!(status.entries.len(), 1);
}

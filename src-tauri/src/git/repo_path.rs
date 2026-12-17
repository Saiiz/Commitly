//! Paths reported by Git, relative to the root of the working tree.
//!
//! A path is kept exactly as Git printed it (bytes, `/`-separated), because a
//! file name does not have to be valid UTF-8. The interface receives two
//! derived values and never sends a path back:
//! - an opaque, stable `id` (hexadecimal bytes), to keep a selection across
//!   refreshes and, in a later phase, to designate a file from the last status;
//! - a display form in which nothing is hidden or reordered: invalid bytes,
//!   control characters and invisible or bidirectional formatting characters
//!   are shown as escapes, so one file name can never pass for another.

use std::fmt::Write as _;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepoPath(Vec<u8>);

impl RepoPath {
    /// Validates a path printed by Git. It must be relative, without empty,
    /// `.` or `..` components. A trailing `/` (a directory) is accepted only
    /// when `directory_allowed` is set, for untracked directories.
    pub fn from_git(raw: &[u8], directory_allowed: bool) -> AppResult<Self> {
        let unexpected = |reason: &str| {
            AppError::GitFailed(format!(
                "unexpected path in Git output ({reason}): {}",
                escape(raw).0
            ))
        };
        if raw.is_empty() {
            return Err(unexpected("empty"));
        }
        if raw.contains(&0) {
            return Err(unexpected("NUL byte"));
        }
        if raw[0] == b'/' {
            return Err(unexpected("absolute"));
        }
        let body = match raw.strip_suffix(b"/") {
            Some(body) if directory_allowed => body,
            Some(_) => return Err(unexpected("trailing slash")),
            None => raw,
        };
        for component in body.split(|&byte| byte == b'/') {
            match component {
                b"" => return Err(unexpected("empty component")),
                b"." | b".." => return Err(unexpected("relative component")),
                _ => {}
            }
            // Names that cannot exist on Windows file systems: Git never
            // reports them there, so seeing one means the output is wrong.
            #[cfg(windows)]
            if component.contains(&b'\\') || component.contains(&b':') {
                return Err(unexpected("not a Windows file name"));
            }
        }
        Ok(Self(raw.to_vec()))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn is_directory(&self) -> bool {
        self.0.ends_with(b"/")
    }

    /// Opaque identifier: the bytes of the path in lowercase hexadecimal.
    pub fn id(&self) -> String {
        let mut id = String::with_capacity(self.0.len() * 2);
        for byte in &self.0 {
            let _ = write!(id, "{byte:02x}");
        }
        id
    }

    /// The path for display, and whether anything had to be escaped.
    pub fn display(&self) -> (String, bool) {
        escape(&self.0)
    }
}

/// Lossless, unambiguous display form of bytes that are usually UTF-8 text.
pub fn escape(raw: &[u8]) -> (String, bool) {
    let mut out = String::with_capacity(raw.len());
    let mut escaped = false;
    let mut rest = raw;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(text) => {
                push_text(&mut out, text, &mut escaped);
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                let (text, tail) = rest.split_at(valid);
                // The prefix up to `valid_up_to` is valid UTF-8 by definition.
                push_text(
                    &mut out,
                    std::str::from_utf8(text).unwrap_or_default(),
                    &mut escaped,
                );
                let invalid = error.error_len().unwrap_or(tail.len());
                for byte in &tail[..invalid] {
                    let _ = write!(out, "\\x{byte:02X}");
                }
                escaped = true;
                rest = &tail[invalid..];
            }
        }
    }
    (out, escaped)
}

fn push_text(out: &mut String, text: &str, escaped: &mut bool) {
    for character in text.chars() {
        let replacement = match character {
            '\\' => Some("\\\\".to_owned()),
            '\n' => Some("\\n".to_owned()),
            '\r' => Some("\\r".to_owned()),
            '\t' => Some("\\t".to_owned()),
            c if c.is_control() || is_invisible(c) => Some(format!("\\u{{{:X}}}", c as u32)),
            _ => None,
        };
        match replacement {
            Some(replacement) => {
                out.push_str(&replacement);
                *escaped = true;
            }
            None => out.push(character),
        }
    }
}

/// Characters that are invisible or change the order in which text is shown:
/// bidirectional controls ("Trojan Source"), zero-width characters, line and
/// paragraph separators, invisible fillers and tag characters.
fn is_invisible(character: char) -> bool {
    matches!(
        u32::from(character),
        0x00AD
            | 0x034F
            | 0x061C
            | 0x115F
            | 0x1160
            | 0x17B4
            | 0x17B5
            | 0x180B..=0x180F
            | 0x200B..=0x200F
            | 0x2028..=0x202E
            | 0x2060..=0x206F
            | 0x3164
            | 0xFEFF
            | 0xFFA0
            | 0xFFF0..=0xFFFB
            | 0xE0000..=0xE0FFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(raw: &[u8]) -> RepoPath {
        RepoPath::from_git(raw, true).unwrap()
    }

    #[test]
    fn accepts_relative_paths() {
        for raw in [
            &b"a.txt"[..],
            b"dir/sub/file.rs",
            b" spaced name ",
            b"-rf",
            b".hidden",
            b"...",
            b"caf\xc3\xa9.txt",
            b"bad\xffname",
        ] {
            RepoPath::from_git(raw, false).unwrap();
        }
        // A backslash is an ordinary character outside Windows.
        #[cfg(not(windows))]
        RepoPath::from_git(b"weird\\name", false).unwrap();
        assert!(path(b"untracked/dir/").is_directory());
        assert!(!path(b"file").is_directory());
    }

    #[test]
    fn rejects_paths_that_could_escape_the_repository() {
        for raw in [
            &b""[..],
            b"/etc/passwd",
            b"../outside",
            b"a/../../outside",
            b"a/./b",
            b".",
            b"..",
            b"a//b",
            b"a\0b",
            b"/",
        ] {
            assert_eq!(
                RepoPath::from_git(raw, true).unwrap_err().code(),
                "git_failed",
                "{raw:?}"
            );
        }
        assert!(RepoPath::from_git(b"dir/", false).is_err());
        assert!(RepoPath::from_git(b"dir//", true).is_err());
    }

    #[test]
    fn ids_are_stable_and_lossless() {
        assert_eq!(path(b"a/b").id(), "612f62");
        assert_eq!(path(b"bad\xff").id(), "626164ff");
        // Two names that display alike still have different ids.
        assert_ne!(path(b"caf\xc3\xa9").id(), path(b"cafe\xcc\x81").id());
    }

    #[test]
    fn displays_plain_names_unchanged() {
        assert_eq!(
            path("src/café/ünïcödé 文件 📄.txt".as_bytes()).display(),
            ("src/café/ünïcödé 文件 📄.txt".to_owned(), false)
        );
    }

    #[test]
    fn escapes_everything_that_could_mislead() {
        let cases: &[(&[u8], &str)] = &[
            (b"line\nbreak", "line\\nbreak"),
            (b"tab\tand\rreturn", "tab\\tand\\rreturn"),
            (b"esc\x1b[31mred", "esc\\u{1B}[31mred"),
            (b"del\x7f", "del\\u{7F}"),
            (b"back\\slash", "back\\\\slash"),
            (b"bad\xffbyte", "bad\\xFFbyte"),
            (b"truncated\xe2\x80", "truncated\\xE2\\x80"),
            ("rtl\u{202E}txt.exe".as_bytes(), "rtl\\u{202E}txt.exe"),
            ("iso\u{2066}late".as_bytes(), "iso\\u{2066}late"),
            ("zero\u{200B}width".as_bytes(), "zero\\u{200B}width"),
            ("bom\u{FEFF}".as_bytes(), "bom\\u{FEFF}"),
            ("line\u{2028}sep".as_bytes(), "line\\u{2028}sep"),
            ("c1\u{85}".as_bytes(), "c1\\u{85}"),
            ("tag\u{E0041}".as_bytes(), "tag\\u{E0041}"),
        ];
        for (raw, expected) in cases {
            assert_eq!(escape(raw), ((*expected).to_owned(), true), "{raw:?}");
        }
    }

    #[test]
    fn an_escaped_name_never_equals_a_real_one() {
        // A file literally named `a\n` (backslash, n) and one named "a" + LF.
        assert_ne!(escape(b"a\\n").0, escape(b"a\n").0);
        assert_ne!(escape(b"a\\xFF").0, escape(b"a\xff").0);
    }

    #[cfg(windows)]
    #[test]
    fn rejects_names_windows_cannot_have() {
        for raw in [&b"weird\\name"[..], b"dir/back\\slash", b"a:b", b"dir/c:"] {
            assert_eq!(
                RepoPath::from_git(raw, true).unwrap_err().code(),
                "git_failed",
                "{raw:?}"
            );
        }
    }
}

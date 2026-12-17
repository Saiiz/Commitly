//! Neutralizes command-running settings that a repository declares for itself.
//!
//! Git reads `.git/config`, and any file it includes, from the repository. A
//! repository received from someone else (an archive, a shared drive) can
//! declare a filter driver whose `clean` command runs as soon as `git status`
//! or `git diff` reads a file, or re-enable a network transport.
//!
//! Settings from the user's own system and global configuration are trusted:
//! that is where tools such as Git LFS register their filters. Settings from
//! every other scope (`local`, `worktree`, and any scope a future Git adds) are
//! neutralized with command-line overrides, which take precedence over every
//! configuration file. When a setting cannot be overridden reliably, the
//! repository is refused instead of being opened without protection.
//!
//! Git LFS, once registered as a trusted filter, reads the repository's own
//! configuration as well. Two of its settings cannot be neutralized from the
//! command line, so a repository that declares them for itself is refused:
//! - `lfs.extension.<name>.*`: Git LFS runs the extension's command for every
//!   file it cleans, that is on every `status` that has to read a file;
//! - `lfs.storage`: Git LFS writes its objects there, anywhere on disk,
//!   instead of under `.git/lfs`.
//!
//! Its other settings only matter for transfers, which Commitly never starts,
//! or are harmless (`lfs.repositoryformatversion`, which Git LFS writes itself).
//! The scan runs again on every revalidation, so a setting added after the
//! repository was opened closes it before any other command runs.
//!
//! Other settings that run commands are handled elsewhere: `core.fsmonitor`,
//! transports and credential helpers in the runner, external diff and textconv
//! drivers by the diff commands (`--no-ext-diff --no-textconv`), pagers by
//! `--no-pager`.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;

use super::runner::{classify_failure, Git};
use crate::error::{AppError, AppResult};

/// Keys that make Git run a command or allow a transport, and every Git LFS
/// key (sorted out by [`check_lfs_setting`]).
const WATCHED_KEYS: &str =
    r"^(filter\..+\.(clean|smudge|process|required)|protocol\..+\.allow|lfs\..+)$";

/// Scopes written by the user (`system`, `global`) or by Commitly (`command`:
/// inherited `GIT_CONFIG_*` variables never reach Git, see the runner).
const TRUSTED_SCOPES: &[&str] = &["system", "global", "command"];

/// Overrides that disable one filter driver. `required=false` is needed too:
/// a required filter whose command is empty makes Git fail.
const FILTER_OVERRIDES: &[(&str, &str)] = &[
    ("clean", ""),
    ("smudge", ""),
    ("process", ""),
    ("required", "false"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigGuard {
    filters: BTreeSet<String>,
    protocols: BTreeSet<String>,
    args: Vec<OsString>,
}

impl ConfigGuard {
    /// Reads the repository's configuration (without running anything) and
    /// computes the overrides. Fails closed: if the configuration cannot be
    /// read, no Git command that reads file contents may run.
    pub fn scan(root: &Path) -> AppResult<Self> {
        let output = Git::new(root)
            .args(["config", "-z", "--show-scope", "--get-regexp", WATCHED_KEYS])
            .output()?;
        match output.exit_code {
            Some(0) => Self::from_entries(&parse_entries(&output.stdout)?),
            // Exit status 1 with no output: no key matches.
            Some(1) if output.stdout.is_empty() => Ok(Self::default()),
            _ => Err(classify_failure(&output.stderr)),
        }
    }

    /// Filter drivers declared by the repository and disabled by this guard.
    pub fn neutralized_filters(&self) -> impl Iterator<Item = &str> {
        self.filters.iter().map(String::as_str)
    }

    /// Transports the repository tried to allow, refused by this guard.
    pub fn neutralized_protocols(&self) -> impl Iterator<Item = &str> {
        self.protocols.iter().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.args.is_empty()
    }

    /// `-c key=value` arguments, placed before the Git subcommand.
    pub(crate) fn args(&self) -> &[OsString] {
        &self.args
    }

    fn from_entries(entries: &[ConfigEntry]) -> AppResult<Self> {
        let mut filters = BTreeSet::new();
        let mut protocols = BTreeSet::new();

        for entry in entries {
            if TRUSTED_SCOPES.contains(&entry.scope.as_str()) {
                continue;
            }
            if is_lfs_key(&entry.key) {
                check_lfs_setting(&entry.key)?;
                continue;
            }
            let (section, name) = split_key(&entry.key)?;
            match section {
                "filter" => filters.insert(checked_name("filter driver", name)?.to_owned()),
                "protocol" => protocols.insert(checked_name("protocol", name)?.to_owned()),
                _ => return Err(unexpected_key(&entry.key)),
            };
        }

        let mut args = Vec::new();
        for name in &filters {
            for (variable, value) in FILTER_OVERRIDES {
                args.push(OsString::from("-c"));
                args.push(OsString::from(format!("filter.{name}.{variable}={value}")));
            }
        }
        for name in &protocols {
            args.push(OsString::from("-c"));
            args.push(OsString::from(format!("protocol.{name}.allow=never")));
        }

        Ok(Self {
            filters,
            protocols,
            args,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ConfigEntry {
    scope: String,
    key: String,
}

/// Parses `git config -z --show-scope --get-regexp` output:
/// `<scope> NUL <key> [LF <value>] NUL`, repeated.
fn parse_entries(stdout: &[u8]) -> AppResult<Vec<ConfigEntry>> {
    let mut fields = stdout.split(|&byte| byte == 0);
    let mut entries = Vec::new();
    while let Some(scope) = fields.next() {
        if scope.is_empty() {
            // Only the empty remainder after the final NUL may be left.
            if fields.next().is_some() {
                return Err(malformed());
            }
            break;
        }
        let entry = fields.next().ok_or_else(malformed)?;
        let key = entry
            .split(|&byte| byte == b'\n')
            .next()
            .unwrap_or_default();
        if key.is_empty() {
            return Err(malformed());
        }
        entries.push(ConfigEntry {
            scope: utf8(scope)?,
            key: utf8(key)?,
        });
    }
    Ok(entries)
}

fn is_lfs_key(key: &str) -> bool {
    key.split_once('.')
        .is_some_and(|(section, _)| section.eq_ignore_ascii_case("lfs"))
}

/// Refuses the Git LFS settings that a repository may not declare for itself.
/// Git keeps the case of subsection names, so `lfs.Extension.x.clean` counts.
fn check_lfs_setting(key: &str) -> AppResult<()> {
    let lower = key.to_ascii_lowercase();
    if lower.starts_with("lfs.extension.") {
        Err(AppError::UnsafeConfiguration(format!(
            "the repository declares the Git LFS extension setting {key:?}, which would \
             make Git LFS run a command whenever it reads a file"
        )))
    } else if lower == "lfs.storage" {
        Err(AppError::UnsafeConfiguration(
            "the repository sets lfs.storage, which would make Git LFS write outside \
             the repository's .git/lfs folder"
                .into(),
        ))
    } else {
        Ok(())
    }
}

/// Splits `section.<name>.variable` into the section and the subsection name.
/// The name may contain dots; the variable never does.
fn split_key(key: &str) -> AppResult<(&str, &str)> {
    let (section, rest) = key.split_once('.').ok_or_else(|| unexpected_key(key))?;
    let (name, _variable) = rest.rsplit_once('.').ok_or_else(|| unexpected_key(key))?;
    Ok((section, name))
}

/// A name that `-c section.<name>.variable=value` cannot carry unambiguously
/// (Git splits the argument at the first `=`) is refused.
fn checked_name<'a>(kind: &str, name: &'a str) -> AppResult<&'a str> {
    if name.is_empty() || name.contains(['=', '\n', '\0']) {
        return Err(AppError::UnsafeConfiguration(format!(
            "the repository declares a {kind} named {name:?}, which cannot be disabled safely"
        )));
    }
    Ok(name)
}

fn utf8(bytes: &[u8]) -> AppResult<String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| {
        AppError::UnsafeConfiguration(
            "the repository configuration contains a non-UTF-8 key".into(),
        )
    })
}

fn malformed() -> AppError {
    AppError::UnsafeConfiguration("unexpected output while reading the configuration".into())
}

fn unexpected_key(key: &str) -> AppError {
    AppError::UnsafeConfiguration(format!("unexpected configuration key {key:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(scope: &str, key: &str) -> ConfigEntry {
        ConfigEntry {
            scope: scope.into(),
            key: key.into(),
        }
    }

    fn args_of(guard: &ConfigGuard) -> Vec<String> {
        guard
            .args()
            .iter()
            .map(|arg| arg.to_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn parses_entries_with_and_without_values() {
        let stdout = b"local\0filter.evil.clean\nsh -c 'x'\0global\0filter.lfs.required\0\
                       worktree\0protocol.ftp.allow\nalways\0";
        assert_eq!(
            parse_entries(stdout).unwrap(),
            vec![
                entry("local", "filter.evil.clean"),
                entry("global", "filter.lfs.required"),
                entry("worktree", "protocol.ftp.allow"),
            ]
        );
        assert_eq!(parse_entries(b"").unwrap(), vec![]);
    }

    #[test]
    fn rejects_malformed_output() {
        assert_eq!(
            parse_entries(b"local\0").unwrap_err().code(),
            "unsafe_configuration"
        );
        assert_eq!(
            parse_entries(b"local\0filter.a.clean\nx\0\0extra\0")
                .unwrap_err()
                .code(),
            "unsafe_configuration"
        );
        assert_eq!(
            parse_entries(b"local\0filter.\xff.clean\nx\0")
                .unwrap_err()
                .code(),
            "unsafe_configuration"
        );
    }

    #[test]
    fn trusts_only_system_global_and_command_scopes() {
        let guard = ConfigGuard::from_entries(&[
            entry("system", "filter.lfs.clean"),
            entry("global", "filter.lfs.process"),
            entry("command", "protocol.https.allow"),
        ])
        .unwrap();
        assert!(guard.is_empty());
    }

    #[test]
    fn neutralizes_every_other_scope() {
        let guard = ConfigGuard::from_entries(&[
            entry("local", "filter.evil.clean"),
            entry("local", "filter.evil.required"),
            entry("worktree", "filter.wt.smudge"),
            entry("unknown", "filter.future.process"),
            entry("local", "protocol.custom.allow"),
        ])
        .unwrap();
        assert_eq!(
            guard.neutralized_filters().collect::<Vec<_>>(),
            ["evil", "future", "wt"]
        );
        assert_eq!(
            guard.neutralized_protocols().collect::<Vec<_>>(),
            ["custom"]
        );
        let args = args_of(&guard);
        for expected in [
            "filter.evil.clean=",
            "filter.evil.smudge=",
            "filter.evil.process=",
            "filter.evil.required=false",
            "protocol.custom.allow=never",
        ] {
            assert!(args.iter().any(|arg| arg == expected), "missing {expected}");
        }
        // Each override is a `-c key=value` pair.
        assert_eq!(args.len(), (3 * FILTER_OVERRIDES.len() + 1) * 2);
        assert!(args.iter().step_by(2).all(|arg| arg == "-c"));
    }

    #[test]
    fn keeps_dots_and_case_in_driver_names() {
        let guard = ConfigGuard::from_entries(&[entry("local", "filter.My.Driver.clean")]).unwrap();
        assert_eq!(
            guard.neutralized_filters().collect::<Vec<_>>(),
            ["My.Driver"]
        );
        assert!(args_of(&guard).contains(&"filter.My.Driver.clean=".to_owned()));
    }

    #[test]
    fn refuses_names_that_cannot_be_overridden() {
        for key in ["filter.a=b.clean", "filter..clean", "protocol.x=y.allow"] {
            let error = ConfigGuard::from_entries(&[entry("local", key)]).unwrap_err();
            assert_eq!(error.code(), "unsafe_configuration", "{key}");
        }
    }

    #[test]
    fn refuses_git_lfs_extensions_and_storage_declared_by_the_repository() {
        for scope in ["local", "worktree", "unknown"] {
            for key in [
                "lfs.extension.evil.clean",
                "lfs.extension.evil.smudge",
                "lfs.extension.evil.priority",
                "lfs.extension.dotted.name.clean",
                "lfs.EXTENSION.Evil.clean",
                "lfs.storage",
            ] {
                let error = ConfigGuard::from_entries(&[
                    entry(scope, "lfs.repositoryformatversion"),
                    entry(scope, key),
                ])
                .unwrap_err();
                assert_eq!(error.code(), "unsafe_configuration", "{scope} {key}");
            }
        }
    }

    #[test]
    fn allows_other_git_lfs_settings() {
        let guard = ConfigGuard::from_entries(&[
            entry("local", "lfs.repositoryformatversion"),
            entry("local", "lfs.url"),
            entry("local", "lfs.fetchinclude"),
            entry("worktree", "lfs.locksverify"),
        ])
        .unwrap();
        assert!(guard.is_empty());
    }

    #[test]
    fn trusts_git_lfs_settings_from_the_user() {
        let guard = ConfigGuard::from_entries(&[
            entry("global", "lfs.extension.tool.clean"),
            entry("system", "lfs.storage"),
            entry("command", "lfs.extension.tool.priority"),
        ])
        .unwrap();
        assert!(guard.is_empty());
    }

    #[test]
    fn refuses_unexpected_keys() {
        let error = ConfigGuard::from_entries(&[entry("local", "core.editor")]).unwrap_err();
        assert_eq!(error.code(), "unsafe_configuration");
    }
}

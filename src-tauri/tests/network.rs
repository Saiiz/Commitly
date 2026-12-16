//! Commitly never connects to the network and never asks for credentials,
//! even when the repository's own configuration tries to allow it.
//!
//! Every remote used here is local (`file://`) or on the loopback interface,
//! so a regression could never reach a real server.

mod common;

use commitly_lib::git::repository::open_repository;
use std::path::Path;

use common::{file_url, marker_command, run_git, setup_command, TempRepo};

/// Whether `object` exists locally, without triggering a fetch.
fn has_object(repo: &Path, object: &str) -> bool {
    setup_command(repo, &["cat-file", "-e", object])
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn never_fetches_missing_objects_of_a_partial_clone() {
    // A server with one commit, and a partial clone that has no file content.
    let seed = TempRepo::init_in("seed", "main");
    seed.write("a.txt", "one\n");
    seed.write("b.txt", "two\n");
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
    // The repository tries to re-enable every transport.
    run_git(&client, &["config", "protocol.allow", "always"]);
    run_git(&client, &["config", "protocol.file.allow", "always"]);
    let blob_a = run_git(&client, &["rev-parse", "HEAD:a.txt"]);
    let blob_b = run_git(&client, &["rev-parse", "HEAD:b.txt"]);
    assert!(!has_object(&client, &blob_a) && !has_object(&client, &blob_b));

    // Control: plain Git downloads a missing object on demand.
    assert!(setup_command(&client, &["cat-file", "-p", &blob_b])
        .output()
        .unwrap()
        .status
        .success());
    assert!(
        has_object(&client, &blob_b),
        "control: plain git fetched b.txt"
    );

    // Opening the partial clone works; reading a missing object fails cleanly.
    // Git that honours `GIT_NO_LAZY_FETCH` does not even try to fetch it and
    // only reports the missing object; older Git tries, and the refused
    // transport stops it.
    let opened = open_repository(client.to_str().unwrap()).unwrap();
    let error = opened
        .git()
        .args(["cat-file", "-p", &blob_a])
        .run()
        .unwrap_err();
    match error.code() {
        "network_blocked" => {}
        "git_failed" => assert!(error.to_string().contains(&blob_a), "{error}"),
        code => panic!("unexpected {code}: {error}"),
    }
    assert!(!has_object(&client, &blob_a), "Commitly must never fetch");
}

#[test]
fn a_repository_cannot_reenable_transports_or_run_its_helpers() {
    let repo = TempRepo::init("main");
    let ssh_marker = repo.marker("ssh-command-ran");
    let credential_marker = repo.marker("credential-helper-ran");
    repo.git(&["config", "protocol.allow", "always"]);
    repo.git(&["config", "protocol.ssh.allow", "always"]);
    repo.git(&["config", "protocol.https.allow", "always"]);
    repo.git(&["config", "protocol.custom.allow", "always"]);
    repo.git(&[
        "config",
        "core.sshCommand",
        &format!("{}; false", marker_command(&ssh_marker)),
    ]);
    repo.git(&[
        "config",
        "credential.helper",
        &format!("!{}; false", marker_command(&credential_marker)),
    ]);
    repo.git(&["remote", "add", "over-ssh", "ssh://127.0.0.1:9/repo.git"]);
    repo.git(&[
        "remote",
        "add",
        "over-https",
        "https://127.0.0.1:9/repo.git",
    ]);
    repo.git(&["remote", "add", "over-custom", "custom::anything"]);

    // Control: plain Git runs the repository's ssh command.
    let _ = repo.git_may_fail(&["ls-remote", "over-ssh"]);
    assert!(
        ssh_marker.exists(),
        "control: plain git runs core.sshCommand"
    );
    std::fs::remove_file(&ssh_marker).unwrap();

    let opened = open_repository(repo.path_str()).unwrap();
    // Every transport the repository allowed is refused again, on top of the
    // refusals the runner applies to all commands.
    assert_eq!(
        opened.guard().neutralized_protocols().collect::<Vec<_>>(),
        ["custom", "https", "ssh"]
    );
    for remote in ["over-ssh", "over-https", "over-custom"] {
        let error = opened.git().args(["ls-remote", remote]).run().unwrap_err();
        assert_eq!(error.code(), "network_blocked", "{remote}: {error}");
    }
    assert!(!ssh_marker.exists(), "core.sshCommand must never run");
    assert!(
        !credential_marker.exists(),
        "credential helpers must never run"
    );
}

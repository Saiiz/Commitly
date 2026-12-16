//! Filters from the user's own global configuration (Git LFS registers itself
//! there) must keep working, while filters declared by the repository are
//! disabled.
//!
//! Runs in its own test binary (own process) because it points `HOME` at a
//! temporary directory, which would race with tests running in parallel.

mod common;

use commitly_lib::git::repository::open_repository;
use commitly_lib::git::runner::Git;
use common::{marker_command, TempRepo};

#[test]
fn global_filters_run_and_repository_filters_do_not() {
    let repo = TempRepo::init("main");
    let home = repo.marker("home");
    std::fs::create_dir_all(&home).unwrap();
    let global_marker = repo.marker("global-filter-ran");
    let local_marker = repo.marker("local-filter-ran");

    // The user's global configuration declares a filter, like `git lfs install`
    // does. A dedicated name avoids clashing with filters that the machine's
    // system configuration may already declare (Git LFS often does).
    std::fs::write(
        home.join(".gitconfig"),
        format!(
            "[filter \"user-tool\"]\n\tclean = {}\n\trequired = true\n",
            marker_command(&global_marker)
        ),
    )
    .unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("USERPROFILE", &home);
    std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));

    // The repository uses that filter and also declares its own.
    repo.write("a.bin", "one\n");
    repo.write("a.txt", "one\n");
    repo.commit_all("init");
    repo.git(&[
        "config",
        "filter.evil.clean",
        &marker_command(&local_marker),
    ]);
    repo.write(
        ".gitattributes",
        "*.bin filter=user-tool\n*.txt filter=evil\n",
    );
    repo.write("a.bin", "two\n");
    repo.write("a.txt", "two\n");

    let opened = open_repository(repo.path_str()).unwrap();
    assert_eq!(opened.info.disabled_filters, ["evil"]);
    Git::new(&opened.root)
        .guarded(&opened.guard)
        .args([
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--",
            "a.bin",
            "a.txt",
        ])
        .run()
        .unwrap();

    assert!(
        global_marker.exists(),
        "the user's global filter must still run"
    );
    assert!(
        !local_marker.exists(),
        "the repository's filter must not run"
    );
}

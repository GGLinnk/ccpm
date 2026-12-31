//! Reading `ccpm.lock` from a file.

use std::fs;

use ccpm_manifest::{Error, LOCKFILE_VERSION, LockedSource, Lockfile};
use tempfile::TempDir;

/// A lockfile holding one git entry whose commit is recorded.
const WITH_COMMIT: &str = "version = 1\n\n\
    [[package]]\nname = \"sprites\"\nversion = \"main\"\n\n\
    [package.source]\ngit = \"https://example.invalid/sprites.git\"\nrev = \"main\"\n\
    commit = \"9fb47434745054e4b5416e48087a87ea91167a65\"\n";

/// Write `text` as a lockfile and read it back.
fn read(text: &str) -> (TempDir, Result<Lockfile, Error>) {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("ccpm.lock");
    fs::write(&path, text).unwrap();
    let lockfile = Lockfile::from_path(&path);
    (directory, lockfile)
}

#[test]
fn a_git_entry_keeps_its_exact_commit_in_this_format() {
    let (_directory, lockfile) = read(WITH_COMMIT);
    let lockfile = lockfile.unwrap();

    assert_eq!(lockfile.version, LOCKFILE_VERSION);
    assert!(matches!(
        &lockfile.packages[0].source,
        LockedSource::Git { commit: Some(commit), .. }
            if commit == "9fb47434745054e4b5416e48087a87ea91167a65",
    ));
    assert_eq!(lockfile.to_toml_string().unwrap(), WITH_COMMIT);
}

#[test]
fn another_format_is_refused_whatever_else_the_file_holds() {
    let (directory, result) = read("version = 2\n\n[[unit]]\nname = \"sprites\"\n");

    assert!(
        matches!(
            &result,
            Err(Error::UnsupportedLockfileVersion { path, found: 2, supported: LOCKFILE_VERSION })
                if path == &directory.path().join("ccpm.lock"),
        ),
        "{result:?}",
    );
}

#[test]
fn a_file_that_does_not_parse_is_named() {
    let (directory, result) = read("version = 1\n<<<<<<< HEAD\n");

    assert!(
        matches!(
            &result,
            Err(Error::ParseFile { path, .. }) if path == &directory.path().join("ccpm.lock"),
        ),
        "{result:?}",
    );
}

#[test]
fn a_write_puts_a_whole_new_file_in_place_of_the_old_one() {
    let before = "version = 1\n# the file before\n";
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("ccpm.lock");
    fs::write(&path, before).unwrap();
    // A second name of the old file shows whether it was rewritten in place.
    let old = directory.path().join("old");
    fs::hard_link(&path, &old).unwrap();

    Lockfile::default().write_to_path(&path).unwrap();

    assert_eq!(fs::read_to_string(&old).unwrap(), before);
    assert_eq!(fs::read_to_string(&path).unwrap(), "version = 1\n");
    let mut names: Vec<_> = fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["ccpm.lock", "old"]);
}

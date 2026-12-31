//! The lockfile across builds, through `ccpm_build::build` and `ccpm_build::lock_project`.

use std::fs;

use ccpm_build::{
    Error, LockOutcome, LockRequest, LockTarget, LockWrite, LockedVersions, lock_project,
};
use ccpm_core::{BackendKind, Target};
use ccpm_manifest::{LockedSource, Lockfile};
use ccpm_resolver::LockedPackageUnavailable;
use ccpm_workspace::Project as Workspace;

use crate::support::{FIRST_VERSION, MockPackage, Project};

/// The version the source moves to.
const NEXT_VERSION: &str = "0.6.0-1";

/// The lockfile an application on `switch-zlib` already has.
const ZLIB_LOCK: &str = "version = 1\n\n\
    [[package]]\nname = \"switch-zlib\"\nversion = \"0.5.0-1\"\n\n\
    [package.source]\nregistry = \"switch-zlib\"\n";

/// An application on `switch-zlib`, which has `switch` and `pc` dependencies of its own.
const TWO_TARGETS: &str = "switch-zlib = {}\n\n\
    [targets.switch]\nbackends = [\"native\"]\n\n\
    [targets.switch.dependencies]\nswitch-curl = {}\n\n\
    [targets.pc]\nbackends = [\"native\"]\n\n\
    [targets.pc.dependencies]\nswitch-deko3d = {}\n";

/// A source going by `backend` and offering `version` of every package.
fn source(backend: &str, version: &str) -> MockPackage {
    MockPackage {
        kind: BackendKind::new(backend).unwrap(),
        version: version.to_owned(),
        installed: Default::default(),
    }
}

/// Lock a project for these targets, each with its package source.
fn lock(
    project: &Project,
    builds: &[(&str, &MockPackage)],
    versions: LockedVersions,
    write: LockWrite,
) -> Result<LockOutcome, Error> {
    let workspace = Workspace::discover(&project.path("")).unwrap();
    let targets: Vec<LockTarget<'_>> = builds
        .iter()
        .map(|&(target, packages)| LockTarget {
            target: Target::new(target).unwrap(),
            packages,
            needed: None,
        })
        .collect();
    lock_project(&LockRequest {
        project: &workspace,
        targets: &targets,
        versions,
        write,
    })
}

fn lock_text(project: &Project) -> String {
    fs::read_to_string(project.path("ccpm.lock")).unwrap()
}

/// Each locked package as its name and version.
fn locked(project: &Project) -> Vec<(String, String)> {
    Lockfile::from_path(project.path("ccpm.lock"))
        .unwrap()
        .packages
        .into_iter()
        .map(|package| (package.name, package.version))
        .collect()
}

fn entry(name: &str, version: &str) -> (String, String) {
    (name.to_owned(), version.to_owned())
}

#[test]
fn an_unchanged_project_keeps_its_lockfile_byte_for_byte() {
    // A checkout may convert the line endings of the file.
    for held in [ZLIB_LOCK.to_owned(), ZLIB_LOCK.replace('\n', "\r\n")] {
        let project = Project::new();
        project.application("switch-zlib = {}\n");
        project.write("ccpm.lock", &held);

        project.build().unwrap();

        assert_eq!(lock_text(&project), held);
    }
}

#[test]
fn a_first_build_writes_the_lockfile_in_the_format_it_always_had() {
    let project = Project::new();
    project.application("switch-zlib = {}\n");

    project.build().unwrap();

    assert_eq!(lock_text(&project), ZLIB_LOCK);
}

#[test]
fn a_build_refuses_a_source_that_moved_and_leaves_the_lockfile() {
    let project = Project::new();
    project.application("switch-zlib = {}\n");
    project.build().unwrap();
    project.offer(NEXT_VERSION);
    project.hold(&[]);

    let error = project.build().unwrap_err();

    assert!(
        matches!(
            &error,
            Error::Resolve(ccpm_resolver::Error::LockedPackagesUnavailable { packages })
                if *packages == [LockedPackageUnavailable::VersionMoved {
                    package: "switch-zlib".to_owned(),
                    locked: vec![FIRST_VERSION.to_owned()],
                    offered: NEXT_VERSION.to_owned(),
                    installed: None,
                }],
        ),
        "{error:?}",
    );
    assert_eq!(lock_text(&project), ZLIB_LOCK);
}

#[test]
fn only_moving_the_versions_takes_what_the_source_offers() {
    let project = Project::new();
    project.application("switch-zlib = {}\n");
    project.build().unwrap();
    project.offer(NEXT_VERSION);

    let outcome = lock(
        &project,
        &[("switch", &source("native", NEXT_VERSION))],
        LockedVersions::Move,
        LockWrite::Allowed,
    )
    .unwrap();

    assert!(outcome.written);
    assert_eq!(locked(&project), [entry("switch-zlib", NEXT_VERSION)]);
    project.build().unwrap();
    assert_eq!(project.held(), [entry("switch-zlib", NEXT_VERSION)]);
    assert_eq!(
        project.take_replaced(),
        ["switch-zlib 0.5.0-1 is installed, and is replaced by the locked 0.6.0-1"],
    );
}

#[test]
fn a_refused_write_writes_no_lockfile() {
    let project = Project::new();
    project.application("switch-zlib = {}\n");
    project.set_lock_write(LockWrite::Refused);

    let error = project.build().unwrap_err();

    assert!(
        matches!(&error, Error::LockfileMissing { path } if path.ends_with("ccpm.lock")),
        "{error:?}",
    );
    assert!(!project.path("ccpm.lock").exists());
}

#[test]
fn a_refused_write_accepts_a_lockfile_that_is_up_to_date_and_no_other() {
    let project = Project::new();
    project.application("switch-zlib = {}\n");
    project.write("ccpm.lock", ZLIB_LOCK);
    project.set_lock_write(LockWrite::Refused);
    project.build().unwrap();

    project.application("switch-curl = {}\nswitch-zlib = {}\n");
    let error = project.build().unwrap_err();

    assert!(
        matches!(
            &error,
            Error::LockfileOutdated { packages, .. } if *packages == ["switch-curl"],
        ),
        "{error:?}",
    );
    assert_eq!(lock_text(&project), ZLIB_LOCK);
}

#[test]
fn the_entries_of_a_target_that_is_not_built_are_kept_while_it_needs_them() {
    let project = Project::new();
    project.application(TWO_TARGETS);
    let native = source("native", FIRST_VERSION);
    lock(
        &project,
        &[("switch", &native), ("pc", &native)],
        LockedVersions::Keep,
        LockWrite::Allowed,
    )
    .unwrap();
    let every_target = lock_text(&project);

    project.build().unwrap();

    assert_eq!(lock_text(&project), every_target);
    assert_eq!(
        locked(&project),
        ["switch-curl", "switch-deko3d", "switch-zlib"].map(|name| entry(name, FIRST_VERSION)),
    );
    project.replace("ccpm.toml", "switch-deko3d = {}\n", "");
    project.build().unwrap();
    assert_eq!(
        locked(&project),
        ["switch-curl", "switch-zlib"].map(|name| entry(name, FIRST_VERSION)),
    );
}

#[test]
fn a_path_package_of_a_target_that_is_not_built_is_kept() {
    let project = Project::new();
    project.application(
        "[targets.switch]\nbackends = [\"native\"]\n\n\
         [targets.pc]\nbackends = [\"native\"]\n\n\
         [targets.pc.dependencies]\nsprites = { path = \"sprites\" }\n",
    );
    project.library("sprites", "");
    let native = source("native", FIRST_VERSION);
    lock(
        &project,
        &[("pc", &native)],
        LockedVersions::Keep,
        LockWrite::Allowed,
    )
    .unwrap();

    project.build().unwrap();

    assert_eq!(locked(&project), [entry("sprites", "0.1.0")]);
}

#[test]
fn every_entry_is_kept_while_a_target_that_is_not_built_cannot_be_read() {
    let project = Project::new();
    project.application(TWO_TARGETS);
    let native = source("native", FIRST_VERSION);
    lock(
        &project,
        &[("switch", &native), ("pc", &native)],
        LockedVersions::Keep,
        LockWrite::Allowed,
    )
    .unwrap();
    let every_target = lock_text(&project);
    project.replace(
        "ccpm.toml",
        "switch-deko3d = {}\n",
        "switch-deko3d = {}\nsprites = { path = \"absent\" }\n",
    );

    project.build().unwrap();

    assert_eq!(lock_text(&project), every_target);
}

/// A workspace of the applications `handheld`, built by `native`, and `desktop`, built by `other`.
///
/// Both use `switch-zlib`, and `desktop` also uses `switch-deko3d`.
fn two_backends() -> Project {
    let project = Project::new();
    project.write(
        "ccpm.toml",
        "[workspace]\nmembers = [\"handheld\", \"desktop\"]\n",
    );
    for (name, target, backend, dependencies) in [
        ("handheld", "switch", "native", "switch-zlib = {}\n"),
        (
            "desktop",
            "pc",
            "other",
            "switch-deko3d = {}\nswitch-zlib = {}\n",
        ),
    ] {
        project.write(
            &format!("{name}/ccpm.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nlanguage = \"c\"\n\
                 kind = \"app\"\n\n[dependencies]\n{dependencies}\n\
                 [targets]\n{target} = [\"{backend}\"]\n"
            ),
        );
    }
    project
}

/// Each registry entry of the lockfile as its name and version.
fn registry_entries(project: &Project) -> Vec<(String, String)> {
    Lockfile::from_path(project.path("ccpm.lock"))
        .unwrap()
        .packages
        .into_iter()
        .filter(|package| matches!(package.source, LockedSource::Registry { .. }))
        .map(|package| (package.name, package.version))
        .collect()
}

#[test]
fn a_member_that_is_not_built_keeps_the_versions_of_its_own_backend() {
    let project = two_backends();
    let native = source("native", FIRST_VERSION);
    let other = source("other", NEXT_VERSION);
    lock(
        &project,
        &[("switch", &native), ("pc", &other)],
        LockedVersions::Keep,
        LockWrite::Allowed,
    )
    .unwrap();
    let both = lock_text(&project);
    assert_eq!(
        registry_entries(&project),
        [
            entry("switch-deko3d", NEXT_VERSION),
            entry("switch-zlib", FIRST_VERSION),
            entry("switch-zlib", NEXT_VERSION),
        ],
    );

    for build in [("switch", &native), ("pc", &other)] {
        let outcome = lock(&project, &[build], LockedVersions::Keep, LockWrite::Refused).unwrap();

        assert!(!outcome.written);
        assert_eq!(lock_text(&project), both);
    }
}

#[test]
fn a_lockfile_that_does_not_parse_stops_the_build_and_is_left_as_it_is() {
    let conflicted = "version = 1\n<<<<<<< HEAD\n";
    let project = Project::new();
    project.application("switch-zlib = {}\n");
    project.write("ccpm.lock", conflicted);

    let error = project.build().unwrap_err();

    assert!(
        matches!(
            &error,
            Error::UnreadableLockfile {
                source: ccpm_manifest::Error::ParseFile { .. },
            },
        ),
        "{error:?}",
    );
    assert_eq!(lock_text(&project), conflicted);
}

#[test]
fn a_package_recorded_once_for_each_target_keeps_one_order_whichever_is_built() {
    let project = Project::new();
    project.application(
        "sprites = { path = \"sprites\" }\n\n\
         [targets.switch]\nbackends = [\"native\"]\n\n\
         [targets.pc]\nbackends = [\"native\"]\n",
    );
    project.library(
        "sprites",
        "\n[targets.switch]\nbackends = [\"native\"]\n\n\
         [targets.switch.dependencies]\nswitch-curl = {}\n\n\
         [targets.pc]\nbackends = [\"native\"]\n\n\
         [targets.pc.dependencies]\nswitch-zlib = {}\n",
    );
    let native = source("native", FIRST_VERSION);
    let builds = [("switch", &native), ("pc", &native)];
    lock(&project, &builds, LockedVersions::Keep, LockWrite::Allowed).unwrap();
    let both = lock_text(&project);
    assert_eq!(both.matches("name = \"sprites\"").count(), 2, "{both}");

    for build in builds {
        let outcome = lock(&project, &[build], LockedVersions::Keep, LockWrite::Refused).unwrap();

        assert!(!outcome.written);
    }
}

#[test]
fn a_build_uses_the_installed_copy_of_a_locked_version_after_the_source_moved() {
    let project = Project::new();
    project.application("switch-zlib = {}\n");
    project.build().unwrap();
    project.offer(NEXT_VERSION);

    project.build().unwrap();

    assert_eq!(project.held(), [entry("switch-zlib", FIRST_VERSION)]);
    assert_eq!(lock_text(&project), ZLIB_LOCK);
    assert!(project.take_replaced().is_empty());
}

#[test]
fn a_build_installs_what_is_not_installed_as_locked_and_says_what_it_replaces() {
    let project = Project::new();
    project.application("switch-curl = {}\nswitch-deko3d = {}\nswitch-zlib = {}\n");
    project.build().unwrap();
    assert!(project.take_replaced().is_empty());
    project.hold(&[("switch-curl", "0.4.0-1"), ("switch-zlib", FIRST_VERSION)]);

    project.build().unwrap();

    assert_eq!(
        project.held(),
        ["switch-curl", "switch-deko3d", "switch-zlib"].map(|name| entry(name, FIRST_VERSION)),
    );
    assert_eq!(
        project.take_replaced(),
        ["switch-curl 0.4.0-1 is installed, and is replaced by the locked 0.5.0-1"],
    );
}

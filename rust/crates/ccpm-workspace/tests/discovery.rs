//! End-to-end discovery and workspace-setting checks over on-disk project trees.

use std::fs;
use std::path::Path;

use ccpm_core::{BackendKind, Profile, Target};
use ccpm_workspace::LoadedPackage;
use tempfile::TempDir;

const STANDALONE_APP: &str = r#"
[package]
name = "screentest101"
version = "1.0.0"
language = "cpp"
kind = "app"
"#;

const WORKSPACE_ROOT: &str = r#"
[workspace]
members = ["app"]

[workspace.targets]
linux = ["llvm"]

[profile.release]
strip = true
"#;

const MEMBER_APP: &str = r#"
[package]
name = "app"
version = "0.1.0"
language = "cpp"
kind = "app"

[profile.release]
opt-level = 3
"#;

const MEMBER_APP_WITH_TARGETS: &str = r#"
[package]
name = "app"
version = "0.1.0"
language = "cpp"
kind = "app"

[targets]
linux = ["gcc"]
"#;

fn write_manifest(dir: &Path, contents: &str) {
    fs::write(dir.join("ccpm.toml"), contents).expect("manifest written");
}

#[test]
fn discovers_a_standalone_package() {
    let temp = TempDir::new().unwrap();
    write_manifest(temp.path(), STANDALONE_APP);

    let loaded = LoadedPackage::discover(temp.path()).expect("package discovered");

    assert_eq!(
        loaded.manifest().package.as_ref().unwrap().name,
        "screentest101",
    );
    assert!(loaded.workspace().is_none());
    // No `[targets]`, so there is nothing to build until one is declared.
    assert!(loaded.targets().is_empty());
    assert_eq!(loaded.default_target(), None);
}

#[test]
fn reports_a_missing_manifest() {
    let temp = TempDir::new().unwrap();
    assert!(LoadedPackage::discover(temp.path()).is_err());
}

#[test]
fn a_member_takes_the_targets_and_profiles_of_the_workspace_root() {
    let temp = TempDir::new().unwrap();
    write_manifest(temp.path(), WORKSPACE_ROOT);
    let app_dir = temp.path().join("app");
    fs::create_dir(&app_dir).unwrap();
    write_manifest(&app_dir, MEMBER_APP);

    let loaded = LoadedPackage::discover(&app_dir).expect("member discovered");
    assert_eq!(loaded.manifest().package.as_ref().unwrap().name, "app");

    let workspace = loaded.workspace().expect("member belongs to a workspace");
    assert_eq!(workspace.member_dirs().unwrap(), vec![app_dir.clone()]);
    assert_eq!(
        workspace.member_manifest_paths().unwrap(),
        vec![app_dir.join("ccpm.toml")],
    );

    // No member `[targets]`, so the workspace `[workspace.targets]` applies.
    let linux = Target::new("linux").unwrap();
    assert_eq!(loaded.default_target(), Some(&linux));
    assert_eq!(
        loaded.backend_for(&linux, None),
        Some(BackendKind::new("llvm").unwrap()),
    );

    // The profiles of a workspace are those of its root: a member's are ignored, so that
    // one build of the workspace compiles a shared library one way.
    let release = loaded.effective_profile(Profile::Release);
    assert_eq!(release.opt_level, None);
    assert_eq!(release.strip, Some(true));
    assert_eq!(release.debug, None);
}

#[test]
fn member_targets_override_the_workspace() {
    let temp = TempDir::new().unwrap();
    write_manifest(temp.path(), WORKSPACE_ROOT);
    let app_dir = temp.path().join("app");
    fs::create_dir(&app_dir).unwrap();
    write_manifest(&app_dir, MEMBER_APP_WITH_TARGETS);

    let loaded = LoadedPackage::discover(&app_dir).expect("member discovered");
    // The member declares its own `[targets]`, shadowing the workspace's.
    let linux = Target::new("linux").unwrap();
    assert_eq!(
        loaded.backend_for(&linux, None),
        Some(BackendKind::new("gcc").unwrap()),
    );
}

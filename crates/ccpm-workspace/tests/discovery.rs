//! End-to-end discovery and setting-merge checks over on-disk project trees.

use std::fs;
use std::path::Path;

use ccpm_core::{BackendKind, Profile};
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

[workspace.backend]
default = "rust"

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

const MEMBER_APP_WITH_BACKEND: &str = r#"
[package]
name = "app"
version = "0.1.0"
language = "cpp"
kind = "app"

[backend]
default = "native"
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
    // No manifest declares a backend, so none is configured; the effective
    // backend falls back to the built-in default.
    assert_eq!(loaded.configured_backend(), None);
    assert_eq!(loaded.effective_backend(), BackendKind::native());
}

#[test]
fn reports_a_missing_manifest() {
    let temp = TempDir::new().unwrap();
    assert!(LoadedPackage::discover(temp.path()).is_err());
}

#[test]
fn discovers_a_workspace_member_and_merges_settings() {
    let temp = TempDir::new().unwrap();
    write_manifest(temp.path(), WORKSPACE_ROOT);
    let app_dir = temp.path().join("app");
    fs::create_dir(&app_dir).unwrap();
    write_manifest(&app_dir, MEMBER_APP);

    let loaded = LoadedPackage::discover(&app_dir).expect("member discovered");
    assert_eq!(loaded.manifest().package.as_ref().unwrap().name, "app");

    let workspace = loaded.workspace().expect("member belongs to a workspace");
    assert_eq!(workspace.member_dirs(), vec![app_dir.clone()]);
    assert_eq!(
        workspace.member_manifest_paths().unwrap(),
        vec![app_dir.join("ccpm.toml")],
    );

    // No member `[backend]`, so the workspace `[workspace.backend]` applies.
    assert_eq!(loaded.configured_backend(), Some(BackendKind::rust()));
    assert_eq!(loaded.effective_backend(), BackendKind::rust());

    // The release profile takes opt-level from the member and strip from the
    // workspace; debug is set by neither.
    let release = loaded.effective_profile(Profile::Release);
    assert_eq!(release.opt_level, Some(3));
    assert_eq!(release.strip, Some(true));
    assert_eq!(release.debug, None);
}

#[test]
fn member_backend_overrides_the_workspace() {
    let temp = TempDir::new().unwrap();
    write_manifest(temp.path(), WORKSPACE_ROOT);
    let app_dir = temp.path().join("app");
    fs::create_dir(&app_dir).unwrap();
    write_manifest(&app_dir, MEMBER_APP_WITH_BACKEND);

    let loaded = LoadedPackage::discover(&app_dir).expect("member discovered");
    assert_eq!(loaded.configured_backend(), Some(BackendKind::native()));
    assert_eq!(loaded.effective_backend(), BackendKind::native());
}

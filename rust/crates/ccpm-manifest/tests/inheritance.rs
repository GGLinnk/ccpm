//! What a manifest read from disk takes from the root of its workspace.

use std::fs;
use std::path::{Path, PathBuf};

use ccpm_core::Target;
use ccpm_manifest::{Dependency, Error, InheritanceError, Manifest};
use tempfile::TempDir;

/// A root sharing package fields, dependencies and targets.
const ROOT: &str = r#"
[workspace]
members = ["apps/*", "libs/shared"]
exclude = ["vendor"]

[workspace.package]
version = "2.1.0"
authors = ["The team"]
description = "Shared description"

[workspace.dependencies]
shared = { path = "libs/shared" }
switch-glm = ">=0.9"

[workspace.targets.switch]
backends = ["dkpm"]

[workspace.targets.switch.dependencies]
deko = { path = "libs/deko" }
"#;

/// A member package declaring only what it must, then `tables`.
fn member(tables: &str) -> String {
    format!("[package]\nname = \"app\"\nlanguage = \"cpp\"\nkind = \"app\"\n{tables}")
}

/// A workspace holding `ROOT` and one member manifest at `directory`.
fn workspace(directory: &str, manifest: &str) -> (TempDir, PathBuf) {
    let root = TempDir::new().unwrap();
    write(root.path(), ROOT);
    let path = write(&root.path().join(directory), manifest);
    (root, path)
}

/// Write `text` as the manifest of `directory`, returning its path.
fn write(directory: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let path = directory.join("ccpm.toml");
    fs::write(&path, text).unwrap();
    path
}

/// The path a dependency declares, with `/` between its components.
fn declared_path(dependency: &Dependency) -> String {
    let Dependency::Path(path) = dependency else {
        panic!("expected a path dependency, got {dependency:?}");
    };
    path.path.to_string_lossy().replace('\\', "/")
}

/// The inheritance failure of reading the manifest at `path`.
fn refusal(path: &Path) -> (InheritanceError, String) {
    match Manifest::from_path(path) {
        Err(Error::Inheritance(error)) => {
            let message = error.to_string();
            (*error, message)
        }
        other => panic!("expected an inheritance failure, got {other:?}"),
    }
}

#[test]
fn a_member_takes_the_package_fields_it_asks_for() {
    let (_root, path) = workspace(
        "apps/one",
        &member(
            "version.workspace = true\nauthors = { workspace = true }\n\
             description.workspace = true\n",
        ),
    );

    let package = Manifest::from_path(&path).unwrap().package.unwrap();

    assert_eq!(package.version.to_string(), "2.1.0");
    assert_eq!(package.authors, ["The team"]);
    assert_eq!(package.description.as_deref(), Some("Shared description"));
}

#[test]
fn a_field_the_member_does_not_ask_for_stays_its_own() {
    let (_root, path) = workspace("apps/one", &member("version = \"0.1.0\"\n"));

    let package = Manifest::from_path(&path).unwrap().package.unwrap();

    assert_eq!(package.version.to_string(), "0.1.0");
    assert!(package.authors.is_empty());
}

#[test]
fn an_inherited_dependency_is_the_roots_with_its_path_seen_from_the_member() {
    let (_root, path) = workspace(
        "apps/one",
        &member(
            "version = \"0.1.0\"\n\n[dependencies]\nshared = { workspace = true }\n\
             switch-glm.workspace = true\n\n[targets.switch]\nbackends = [\"dkpm\"]\n\n\
             [targets.switch.dependencies]\nshared.workspace = true\n",
        ),
    );

    let manifest = Manifest::from_path(&path).unwrap();

    assert_eq!(
        declared_path(&manifest.dependencies["shared"]),
        "../../libs/shared"
    );
    assert_eq!(manifest.dependencies["switch-glm"].version(), Some(">=0.9"));
    let switch = Target::new("switch").unwrap();
    assert_eq!(
        declared_path(&manifest.dependencies_for(&switch)["shared"]),
        "../../libs/shared"
    );
}

#[test]
fn a_package_without_targets_takes_those_of_the_workspace_and_their_dependencies() {
    let (_root, path) = workspace("apps/one", &member("version = \"0.1.0\"\n"));

    let manifest = Manifest::from_path(&path).unwrap();

    let switch = Target::new("switch").unwrap();
    assert_eq!(manifest.targets.default_target(), Some(&switch));
    assert_eq!(
        declared_path(&manifest.dependencies_for(&switch)["deko"]),
        "../../libs/deko"
    );
}

#[test]
fn a_field_missing_at_the_root_is_refused_naming_both() {
    let root = TempDir::new().unwrap();
    write(root.path(), "[workspace]\nmembers = [\"app\"]\n");
    let path = write(
        &root.path().join("app"),
        &member("version.workspace = true\n"),
    );

    let (error, message) = refusal(&path);

    assert!(
        matches!(&error, InheritanceError::MissingAtRoot { entry, .. } if entry == "package.version"),
        "{error:?}"
    );
    assert!(message.contains(&path.display().to_string()), "{message}");
    let root_manifest = root.path().join("ccpm.toml").display().to_string();
    assert!(message.contains(&root_manifest), "{message}");
    assert!(message.contains("workspace.package.version"), "{message}");
}

#[test]
fn a_dependency_missing_at_the_root_is_refused_naming_both() {
    let (root, path) = workspace(
        "apps/one",
        &member("version = \"0.1.0\"\n\n[dependencies]\nabsent.workspace = true\n"),
    );

    let (_, message) = refusal(&path);

    assert!(message.contains(&path.display().to_string()), "{message}");
    let root_manifest = root.path().join("ccpm.toml").display().to_string();
    assert!(message.contains(&root_manifest), "{message}");
    assert!(
        message.contains("workspace.dependencies.absent"),
        "{message}"
    );
}

#[test]
fn inheriting_outside_a_workspace_is_refused() {
    let lone = TempDir::new().unwrap();
    let path = write(lone.path(), &member("version.workspace = true\n"));

    let (error, _) = refusal(&path);

    assert!(
        matches!(error, InheritanceError::NoWorkspace { .. }),
        "{error:?}"
    );
}

#[test]
fn an_excluded_directory_takes_nothing_from_the_workspace() {
    let (_root, path) = workspace("vendor/other", &member("version = \"0.1.0\"\n"));

    let manifest = Manifest::from_path(&path).unwrap();

    assert!(manifest.targets.is_empty());
}

#[test]
fn an_inherited_entry_holds_the_marker_and_nothing_else() {
    for entry in [
        "version = { workspace = false }\n",
        "version = \"0.1.0\"\n[dependencies]\nshared = { workspace = true, links = \"x\" }\n",
    ] {
        let (_root, path) = workspace("apps/one", &member(entry));

        let (error, _) = refusal(&path);

        assert!(
            matches!(error, InheritanceError::Malformed { .. }),
            "{entry}: {error:?}"
        );
    }
}

#[test]
fn a_package_outside_the_root_names_its_workspace() {
    let parent = TempDir::new().unwrap();
    write(&parent.path().join("root"), ROOT);
    let outside = member("workspace = \"../root\"\nversion.workspace = true\n");
    let path = write(&parent.path().join("outside"), &outside);

    let package = Manifest::from_path(&path).unwrap().package.unwrap();

    assert_eq!(package.version.to_string(), "2.1.0");

    let lost = member("workspace = \"../nowhere\"\nversion.workspace = true\n");
    let path = write(&parent.path().join("lost"), &lost);
    let (error, _) = refusal(&path);
    assert!(
        matches!(error, InheritanceError::NamedWorkspaceMissing { .. }),
        "{error:?}"
    );

    write(
        &parent.path().join("plain"),
        &member("version = \"0.1.0\"\n"),
    );
    let other = member("workspace = \"../plain\"\nversion.workspace = true\n");
    let path = write(&parent.path().join("other"), &other);
    let (error, _) = refusal(&path);
    assert!(
        matches!(error, InheritanceError::NotAWorkspace { .. }),
        "{error:?}"
    );
}

#[test]
fn a_member_says_beside_the_marker_how_it_depends() {
    let (_root, path) = workspace(
        "apps/one",
        &member(
            "version = \"0.1.0\"\n\n[dependencies]\n\
             shared = { workspace = true, optional = true, default-features = false }\n\
             switch-glm = { workspace = true, features = [\"simd\"] }\n",
        ),
    );

    let manifest = Manifest::from_path(&path).unwrap();

    let shared = &manifest.dependencies["shared"];
    assert_eq!(declared_path(shared), "../../libs/shared");
    assert!(shared.is_optional());
    assert!(!shared.uses_default_features());
    let glm = &manifest.dependencies["switch-glm"];
    assert_eq!(glm.version(), Some(">=0.9"));
    assert_eq!(glm.features(), ["simd"]);
    assert!(!glm.is_optional());
    assert!(glm.uses_default_features());
}

#[test]
fn a_member_adds_to_the_features_of_the_root_and_overrides_its_default_features() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "[workspace]\nmembers = [\"quiet\", \"loud\"]\n\n[workspace.dependencies]\n\
         net = { path = \"net\", features = [\"tls\"], default-features = false }\n",
    );
    let depending = |directory: &str, keys: &str| {
        let manifest = member(&format!(
            "version = \"0.1.0\"\n\n[dependencies]\nnet = {{ workspace = true{keys} }}\n"
        ));
        let path = write(&root.path().join(directory), &manifest);
        Manifest::from_path(&path).unwrap().dependencies["net"].clone()
    };

    let quiet = depending("quiet", "");
    let loud = depending("loud", ", features = [\"http2\"], default-features = true");

    assert_eq!(quiet.features(), ["tls"]);
    assert!(!quiet.uses_default_features());
    assert_eq!(loud.features(), ["tls", "http2"]);
    assert!(loud.uses_default_features());
}

#[test]
fn a_key_beside_the_marker_that_does_not_read_is_refused_with_why() {
    let (_root, path) = workspace(
        "apps/one",
        &member(
            "version = \"0.1.0\"\n[dependencies]\nshared = { workspace = true, optional = 1 }\n",
        ),
    );

    let (error, _) = refusal(&path);

    assert!(
        matches!(&error, InheritanceError::Malformed { entry, source: Some(_), .. }
            if entry == "dependencies.shared"),
        "{error:?}"
    );
}

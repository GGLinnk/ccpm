//! Shared project scaffolding for the `new` and `init` subcommands.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use ccpm_core::{BackendKind, Language, Target, Version};
use ccpm_manifest::{
    Assets, BackendSelector, BuildConfig, Manifest, Package, PackageKind, TargetSpec, Targets,
};

/// A minimal Switch application source file.
const SOURCE_STUB: &str = "\
#include <cstdio>

#include <switch.h>

int main(int argc, char** argv) {
    consoleInit(NULL);
    printf(\"Hello from ccpm!\\n\");
    while (appletMainLoop()) {
        consoleUpdate(NULL);
    }
    consoleExit(NULL);
    return 0;
}
";

/// Write an application manifest as the `ccpm.toml` of a project directory.
pub(crate) fn write_manifest(project_dir: &Path, manifest: &Manifest) -> Result<()> {
    let manifest_path = project_dir.join("ccpm.toml");
    let toml = manifest.to_toml_string().context("serializing ccpm.toml")?;
    fs::write(&manifest_path, toml).with_context(|| format!("writing {}", manifest_path.display()))
}

/// Write a minimal Switch source file unless one already exists.
pub(crate) fn write_source_stub(project_dir: &Path) -> Result<()> {
    let source_dir = project_dir.join("source");
    fs::create_dir_all(&source_dir)
        .with_context(|| format!("creating {}", source_dir.display()))?;
    let main = source_dir.join("main.cpp");
    if !main.exists() {
        fs::write(&main, SOURCE_STUB).with_context(|| format!("writing {}", main.display()))?;
    }
    Ok(())
}

/// Build the default application manifest for a new project.
///
/// Refused when the manifest would not load, so a command learns it before writing anything.
pub(crate) fn default_manifest(name: &str) -> Result<Manifest> {
    let package = Package {
        name: name.to_owned(),
        workspace: None,
        version: Version::parse("0.1.0").context("constructing the default version")?,
        authors: Vec::new(),
        language: Language::Cpp,
        kind: PackageKind::App,
        description: None,
        nacp: None,
        assets: Assets::default(),
        build: BuildConfig {
            sources: vec!["source".into()],
            includes: vec!["source".into()],
            ..BuildConfig::default()
        },
    };
    // A fresh project targets the Switch through devkitPro explicitly; nothing
    // is built until [targets] names a platform and its backend.
    let switch = Target::new("switch").context("constructing the default target")?;
    let dkpm = BackendKind::new("dkpm").context("constructing the default backend")?;
    let mut targets = BTreeMap::new();
    targets.insert(
        switch,
        TargetSpec::Backends(vec![BackendSelector::Name(dkpm)]),
    );
    let manifest = Manifest {
        package: Some(package),
        targets: Targets(targets),
        ..Manifest::default()
    };
    manifest
        .validate()
        .with_context(|| format!("creating a project named {name:?}"))?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use ccpm_manifest::{Manifest, PackageKind};
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn writes_a_parseable_default_manifest() {
        let temp = TempDir::new().unwrap();
        write_manifest(temp.path(), &default_manifest("demoapp").unwrap()).unwrap();

        let manifest = Manifest::from_path(temp.path().join("ccpm.toml")).unwrap();
        // The generated manifest names its target and backend explicitly, so a
        // fresh project opts into Switch/devkitPro rather than inheriting a
        // hidden default.
        let switch = Target::new("switch").unwrap();
        assert_eq!(manifest.targets.default_target(), Some(&switch));
        assert_eq!(
            manifest.targets.get(&switch).unwrap().select_backend(None),
            Some(&BackendKind::new("dkpm").unwrap()),
        );
        let package = manifest.package.expect("manifest has a package");
        assert_eq!(package.name, "demoapp");
        assert_eq!(package.kind, PackageKind::App);
        assert_eq!(package.language, Language::Cpp);
    }

    #[test]
    fn refuses_a_project_name_that_cannot_be_a_package_name() {
        assert!(default_manifest("some|name").is_err());
    }

    #[test]
    fn writes_a_source_stub() {
        let temp = TempDir::new().unwrap();
        write_source_stub(temp.path()).unwrap();
        assert!(temp.path().join("source").join("main.cpp").is_file());
    }
}

//! Shared project scaffolding for the `new` and `init` subcommands.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use ccpm_core::{Language, Version};
use ccpm_manifest::{Assets, BuildConfig, Manifest, Package, PackageKind, Targets};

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

/// Write a default application `ccpm.toml` into a project directory.
pub(crate) fn write_manifest(project_dir: &Path, name: &str) -> Result<()> {
    let manifest_path = project_dir.join("ccpm.toml");
    let toml = default_manifest(name)?
        .to_toml_string()
        .context("serializing ccpm.toml")?;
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
fn default_manifest(name: &str) -> Result<Manifest> {
    let package = Package {
        name: name.to_owned(),
        version: Version::parse("0.1.0").context("constructing the default version")?,
        authors: Vec::new(),
        language: Language::Cpp,
        kind: PackageKind::App,
        description: None,
        targets: Targets::default(),
        nacp: None,
        assets: Assets::default(),
        build: BuildConfig {
            sources: vec!["source".into()],
            includes: vec!["source".into()],
            ..BuildConfig::default()
        },
    };
    Ok(Manifest {
        package: Some(package),
        ..Manifest::default()
    })
}

#[cfg(test)]
mod tests {
    use ccpm_manifest::{Manifest, PackageKind};
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn writes_a_parseable_default_manifest() {
        let temp = TempDir::new().unwrap();
        write_manifest(temp.path(), "demoapp").unwrap();

        let manifest = Manifest::from_path(temp.path().join("ccpm.toml")).unwrap();
        let package = manifest.package.expect("manifest has a package");
        assert_eq!(package.name, "demoapp");
        assert_eq!(package.kind, PackageKind::App);
        assert_eq!(package.language, Language::Cpp);
    }

    #[test]
    fn writes_a_source_stub() {
        let temp = TempDir::new().unwrap();
        write_source_stub(temp.path()).unwrap();
        assert!(temp.path().join("source").join("main.cpp").is_file());
    }
}

//! The content of a `ccpm.toml` file.

use std::collections::BTreeMap;
use std::path::Path;

use ccpm_core::{Profile, Target};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::manifest::ProfileConfig;
use crate::manifest::{Dependency, Library, Package, Targets, Workspace};
use crate::{inherit, toml_io, validate};

/// A parsed `ccpm.toml` manifest.
///
/// A manifest may describe a package (`[package]`, optionally with `[lib]`),
/// a workspace root (`[workspace]`), or both. The `[targets]`,
/// `[dependencies]`, `[features]`, and `[profile.*]` tables apply to
/// whichever is present.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Manifest {
    /// The `[package]` table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<Package>,
    /// The `[lib]` table, present on library packages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lib: Option<Library>,
    /// The `[workspace]` table, present on workspace-root manifests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Workspace>,
    /// The `[targets]` table: each platform the project builds for and the
    /// backend that builds it.
    #[serde(default, skip_serializing_if = "Targets::is_empty")]
    pub targets: Targets,
    /// The `[dependencies]` table, keyed by dependency name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dependencies: BTreeMap<String, Dependency>,
    /// The `[features]` table, mapping a feature to the items it enables.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub features: BTreeMap<String, Vec<String>>,
    /// The `[profile.*]` tables, keyed by profile.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profile: BTreeMap<Profile, ProfileConfig>,
}

impl Manifest {
    /// Parse a manifest from TOML text.
    pub fn from_toml_str(text: &str) -> Result<Self> {
        toml_io::parse_str(text)
    }

    /// Read, complete and validate a manifest file.
    ///
    /// Each `{ workspace = true }` entry holds the value of the workspace root.
    /// A package declaring no `[targets]` holds those of `[workspace.targets]`.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let manifest = inherit::read_manifest(path)?;
        validate::validate(&manifest).map_err(|source| Error::InvalidFile {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(manifest)
    }

    /// Serialize the manifest to TOML text.
    pub fn to_toml_string(&self) -> Result<String> {
        toml_io::to_string(self)
    }

    /// Serialize the manifest and write it to a file.
    pub fn write_to_path(&self, path: impl AsRef<Path>) -> Result<()> {
        toml_io::write_file(self, path.as_ref())
    }

    /// The configuration of `profile`, empty when the manifest declares none.
    pub fn profile_config(&self, profile: Profile) -> ProfileConfig {
        self.profile.get(&profile).cloned().unwrap_or_default()
    }

    /// Check the manifest against the schema invariants.
    pub fn validate(&self) -> Result<()> {
        validate::validate(self)?;
        Ok(())
    }

    /// Every declaration of every dependency table, `[dependencies]` then each target's overlay.
    ///
    /// A name declared in several tables comes once for each.
    pub fn declared_dependencies(&self) -> impl Iterator<Item = (&str, &Dependency)> {
        let overlays = self
            .targets
            .iter()
            .filter_map(|(_, spec)| spec.dependencies())
            .flatten();
        self.dependencies
            .iter()
            .chain(overlays)
            .map(|(name, dependency)| (name.as_str(), dependency))
    }

    /// The effective dependencies for a build target: the global
    /// `[dependencies]` table overlaid with the target's own
    /// `[targets.<target>.dependencies]` entries, which add to or override the
    /// global ones by name.
    pub fn dependencies_for(&self, target: &Target) -> BTreeMap<String, Dependency> {
        let mut effective = self.dependencies.clone();
        if let Some(spec) = self.targets.get(target)
            && let Some(overlay) = spec.dependencies()
        {
            for (name, dependency) in overlay {
                effective.insert(name.clone(), dependency.clone());
            }
        }
        effective
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_overlay_adds_to_and_overrides_the_global_table() {
        let manifest = Manifest::from_toml_str(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nswitch-glm = \"1.0\"\n\n\
             [targets.switch]\nbackends = [\"dkpm\"]\n\n\
             [targets.switch.dependencies]\n\
             switch-glm = \"2.0\"\nswitch-deko3d = { links = \"deko3d\" }\n",
        )
        .unwrap();

        let switch = Target::new("switch").unwrap();
        let effective = manifest.dependencies_for(&switch);
        // The overlay overrides the global requirement and adds a new package.
        assert_eq!(effective.get("switch-glm").unwrap().version(), Some("2.0"));
        assert!(effective.contains_key("switch-deko3d"));

        // A target with no overlay sees only the global table.
        let linux = Target::new("linux").unwrap();
        let global = manifest.dependencies_for(&linux);
        assert_eq!(global.get("switch-glm").unwrap().version(), Some("1.0"));
        assert!(!global.contains_key("switch-deko3d"));
    }
}

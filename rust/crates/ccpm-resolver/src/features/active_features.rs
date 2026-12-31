//! What one activation turned on.

use std::collections::{BTreeMap, BTreeSet};

use ccpm_core::Target;
use ccpm_manifest::{Dependency, LockedSource, Lockfile, Manifest};

/// The features and optional dependencies activated in a graph, one set for each package name.
///
/// It is what [`activate`](crate::activate) computes: the union of what every user of a package asks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveFeatures {
    pub(super) packages: BTreeMap<String, ActivePackage>,
    /// Each root and each package something depends on, whatever its source.
    pub(super) reached: BTreeSet<String>,
    /// Each git dependency with a feature asked of it, whose manifest is not read.
    pub(crate) unfetched: BTreeSet<(String, String)>,
}

/// What is activated of one path package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ActivePackage {
    /// The active features.
    pub features: BTreeSet<String>,
    /// The optional dependencies a feature activates, by the name of their entries.
    pub optional: BTreeSet<String>,
    /// The names of the packages this one depends on.
    pub children: BTreeSet<String>,
}

impl ActiveFeatures {
    /// The active features of `package`, in order of name.
    pub fn features_of(&self, package: &str) -> impl Iterator<Item = &str> {
        self.packages
            .get(package)
            .into_iter()
            .flat_map(|active| active.features.iter().map(String::as_str))
    }

    /// The dependencies `manifest` declares for `target` that this activation builds.
    ///
    /// An optional one is among them when a feature activates it.
    pub fn dependencies_of(
        &self,
        manifest: &Manifest,
        target: &Target,
    ) -> BTreeMap<String, Dependency> {
        let name = manifest
            .package
            .as_ref()
            .map_or("", |package| package.name.as_str());
        let active = self.packages.get(name);
        let mut dependencies = manifest.dependencies_for(target);
        dependencies.retain(|entry, dependency| {
            !dependency.is_optional()
                || active.is_some_and(|active| active.optional.contains(entry))
        });
        dependencies
    }

    /// The part of a lockfile this activation builds.
    ///
    /// A path package keeps the dependencies activated of it, a registry package all of its own.
    pub fn restrict(&self, lockfile: &Lockfile) -> Lockfile {
        let mut needed: BTreeSet<&str> = self.reached.iter().map(String::as_str).collect();
        let mut pending: Vec<&str> = needed.iter().copied().collect();
        while let Some(name) = pending.pop() {
            let registry = lockfile.packages.iter().filter(|locked| {
                locked.name == name && matches!(locked.source, LockedSource::Registry { .. })
            });
            for dependency in registry.flat_map(|locked| &locked.dependencies) {
                if needed.insert(dependency) {
                    pending.push(dependency);
                }
            }
        }
        let mut packages = lockfile.packages.clone();
        packages.retain(|locked| needed.contains(locked.name.as_str()));
        for locked in &mut packages {
            if matches!(locked.source, LockedSource::Path { .. })
                && let Some(active) = self.packages.get(&locked.name)
            {
                locked
                    .dependencies
                    .retain(|dependency| active.children.contains(dependency));
            }
        }
        Lockfile {
            version: lockfile.version,
            packages,
        }
    }
}

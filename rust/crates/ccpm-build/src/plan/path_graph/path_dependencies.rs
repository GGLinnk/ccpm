//! The walk over the path dependencies of a consumer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ccpm_core::Target;
use ccpm_manifest::{Dependency, MANIFEST_FILE_NAME, Manifest};
use ccpm_resolver::ActiveFeatures;

use crate::error::{Error, Result};
use crate::plan::path_graph::{DirectorySpellings, PathPackage};

/// The path dependencies of a consumer, transitively.
pub(in crate::plan) struct PathDependencies {
    /// Each package once, in the order the walk first reaches it.
    pub packages: Vec<PathPackage>,
    /// Indices into `packages`, each before the indices of the packages it depends on.
    pub link_order: Vec<usize>,
}

impl PathDependencies {
    /// Every path dependency among `declared`, transitively, each package name once.
    ///
    /// `manifest_dir` is that of the manifest declaring them.
    /// A package reached takes the dependencies `active` builds of it.
    pub(in crate::plan) fn walk(
        declared: &BTreeMap<String, Dependency>,
        manifest_dir: &Path,
        target: &Target,
        active: &ActiveFeatures,
        spellings: &mut DirectorySpellings,
    ) -> Result<Self> {
        let mut walk = PathWalk {
            target,
            active,
            spellings,
            visited: BTreeMap::new(),
            packages: Vec::new(),
            finished: Vec::new(),
        };
        walk.visit(declared, manifest_dir)?;
        // A static linker reads each archive once, so a shared package follows all of its users.
        walk.finished.reverse();
        Ok(PathDependencies {
            packages: walk.packages,
            link_order: walk.finished,
        })
    }

    /// The include directories every library exports, in walk order.
    pub(in crate::plan) fn include_dirs(&self) -> Vec<PathBuf> {
        self.exports_of(0..self.packages.len())
    }

    /// The names of the packages whose headers [`PathDependencies::include_dirs`] gives.
    pub(in crate::plan) fn exporters(&self) -> BTreeSet<&str> {
        self.exporters_of(0..self.packages.len())
    }

    /// The include directories one package compiles against among the libraries.
    ///
    /// Its own come first, then those of the packages it depends on, transitively.
    /// A package it does not depend on exports nothing to it.
    /// The order follows its declarations, so every consumer of the package plans the same one.
    pub(in crate::plan) fn include_dirs_for(&self, index: usize) -> Vec<PathBuf> {
        let reached = self.reached_from(index);
        self.exports_of(std::iter::once(index).chain(reached))
    }

    /// The names of the packages whose headers [`PathDependencies::include_dirs_for`] gives.
    pub(in crate::plan) fn exporters_for(&self, index: usize) -> BTreeSet<&str> {
        let reached = self.reached_from(index);
        self.exporters_of(std::iter::once(index).chain(reached))
    }

    /// Indices of every package one package depends on, transitively.
    ///
    /// Each comes before what it declares, and declarations are followed in their order.
    fn reached_from(&self, index: usize) -> Vec<usize> {
        let mut reached = Vec::new();
        let mut seen = BTreeSet::from([index]);
        let declared = |of: usize| self.packages[of].dependencies.iter().rev().copied();
        let mut pending: Vec<usize> = declared(index).collect();
        while let Some(current) = pending.pop() {
            if seen.insert(current) {
                reached.push(current);
                pending.extend(declared(current));
            }
        }
        reached
    }

    /// The names of the packages at `order` that export a directory of headers.
    fn exporters_of(&self, order: impl Iterator<Item = usize>) -> BTreeSet<&str> {
        order
            .map(|index| &self.packages[index])
            .filter(|package| {
                package
                    .library
                    .as_ref()
                    .is_some_and(|library| !library.includes.is_empty())
            })
            .map(|package| package.package.name.as_str())
            .collect()
    }

    /// The include directories exported by the packages at `order`, without repeats.
    fn exports_of(&self, order: impl Iterator<Item = usize>) -> Vec<PathBuf> {
        let mut seen = BTreeSet::new();
        order
            .map(|index| &self.packages[index])
            .filter_map(|package| package.library.as_ref().map(|library| (package, library)))
            .flat_map(|(package, library)| {
                library
                    .includes
                    .iter()
                    .map(|include| package.directory.join(include))
            })
            .filter(|include| seen.insert(include.clone()))
            .collect()
    }
}

/// The directory of each package reached by path from `declared`, under its name.
pub(crate) fn path_directories(
    declared: &BTreeMap<String, Dependency>,
    manifest_dir: &Path,
    target: &Target,
    active: &ActiveFeatures,
) -> Result<BTreeMap<String, PathBuf>> {
    let mut spellings = DirectorySpellings::default();
    let walked = PathDependencies::walk(declared, manifest_dir, target, active, &mut spellings)?;
    Ok(walked
        .packages
        .into_iter()
        .map(|reached| (reached.package.name, reached.directory))
        .collect())
}

/// The state of one walk over a consumer's path dependencies.
struct PathWalk<'a> {
    target: &'a Target,
    active: &'a ActiveFeatures,
    spellings: &'a mut DirectorySpellings,
    /// Package name to index into `packages`.
    visited: BTreeMap<String, usize>,
    packages: Vec<PathPackage>,
    /// Indices into `packages`, each after the indices of the packages it depends on.
    finished: Vec<usize>,
}

impl PathWalk<'_> {
    /// Record the path dependencies among those one manifest declares, then theirs.
    ///
    /// Returns the indices of the manifest's own path dependencies.
    fn visit(
        &mut self,
        dependencies: &BTreeMap<String, Dependency>,
        manifest_dir: &Path,
    ) -> Result<Vec<usize>> {
        let mut direct = Vec::new();
        for dependency in dependencies.values() {
            let Dependency::Path(path_dependency) = dependency else {
                continue;
            };
            let declared = manifest_dir.join(&path_dependency.path);
            let dependency_manifest = Manifest::from_path(declared.join(MANIFEST_FILE_NAME))?;
            let package = dependency_manifest.package.clone().ok_or_else(|| {
                Error::DependencyNotAPackage {
                    path: declared.clone(),
                }
            })?;
            // Resolution allows one directory per name, so a walked name is this package.
            if let Some(&index) = self.visited.get(&package.name) {
                direct.push(index);
                continue;
            }
            // One spelling for each directory, so every consumer plans the same steps.
            let directory = self.spellings.of(&declared).map_err(|source| Error::Io {
                path: declared,
                source,
            })?;
            let index = self.packages.len();
            self.visited.insert(package.name.clone(), index);
            let declared = self
                .active
                .dependencies_of(&dependency_manifest, self.target);
            // The package takes its index before what it declares takes theirs.
            self.packages.push(PathPackage {
                package,
                directory: directory.clone(),
                library: dependency_manifest.lib,
                declared: BTreeMap::new(),
                dependencies: Vec::new(),
            });
            let dependencies = self.visit(&declared, &directory)?;
            self.packages[index].dependencies = dependencies;
            self.packages[index].declared = declared;
            self.finished.push(index);
            direct.push(index);
        }
        Ok(direct)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    /// Write a library in `root/name` that depends by path on `dependencies`.
    fn library(root: &Path, name: &str, dependencies: &[&str]) {
        let directory = root.join(name);
        fs::create_dir_all(&directory).unwrap();
        let table: String = dependencies
            .iter()
            .map(|dependency| format!("{dependency} = {{ path = \"../{dependency}\" }}\n"))
            .collect();
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"lib\"\n\n\
             [lib]\nincludes = [\"include\"]\n\n[dependencies]\n{table}"
        );
        fs::write(directory.join(MANIFEST_FILE_NAME), manifest).unwrap();
    }

    /// Walk a consumer in `root` that depends by path on `dependencies`.
    fn walk(root: &Path, dependencies: &[&str]) -> Result<PathDependencies> {
        let table: String = dependencies
            .iter()
            .map(|dependency| format!("{dependency} = {{ path = \"{dependency}\" }}\n"))
            .collect();
        let consumer = Manifest::from_toml_str(&format!("[dependencies]\n{table}")).unwrap();
        let mut spellings = DirectorySpellings::default();
        let switch = Target::new("switch").unwrap();
        PathDependencies::walk(
            &consumer.dependencies,
            root,
            &switch,
            &ActiveFeatures::default(),
            &mut spellings,
        )
    }

    #[test]
    fn a_shared_package_is_linked_after_all_of_its_users() {
        let root = TempDir::new().unwrap();
        library(root.path(), "alpha", &["gamma"]);
        library(root.path(), "beta", &["gamma"]);
        library(root.path(), "gamma", &[]);

        let dependencies = walk(root.path(), &["alpha", "beta"]).unwrap();

        let order: Vec<&str> = dependencies
            .link_order
            .iter()
            .map(|&index| dependencies.packages[index].package.name.as_str())
            .collect();
        assert_eq!(order, ["beta", "alpha", "gamma"]);
    }

    #[test]
    fn a_package_searches_itself_then_its_dependencies_and_no_other() {
        let root = TempDir::new().unwrap();
        library(root.path(), "alpha", &[]);
        library(root.path(), "beta", &["delta"]);
        library(root.path(), "delta", &[]);

        let dependencies = walk(root.path(), &["alpha", "beta"]).unwrap();
        let beta = dependencies
            .packages
            .iter()
            .position(|package| package.package.name == "beta")
            .unwrap();

        let includes = dependencies.include_dirs_for(beta);
        assert_eq!(includes.len(), 2, "{includes:?}");
        assert!(includes[0].ends_with("beta/include"));
        assert!(includes[1].ends_with("delta/include"));
    }

    #[test]
    fn a_package_searches_its_dependencies_in_one_order_for_every_consumer() {
        let root = TempDir::new().unwrap();
        library(root.path(), "alpha", &[]);
        library(root.path(), "omega", &[]);
        library(root.path(), "shared", &["alpha", "omega"]);
        // Sorts before `shared`, so this consumer walks `omega` ahead of `alpha`.
        library(root.path(), "first", &["omega"]);
        let searched_by_shared = |consumer: &[&str]| {
            let dependencies = walk(root.path(), consumer).unwrap();
            let shared = dependencies
                .packages
                .iter()
                .position(|package| package.package.name == "shared")
                .unwrap();
            dependencies.include_dirs_for(shared)
        };

        assert_eq!(
            searched_by_shared(&["shared"]),
            searched_by_shared(&["first", "shared"]),
        );
    }

    #[test]
    fn a_dependency_without_a_package_table_is_reported() {
        let root = TempDir::new().unwrap();
        let directory = root.path().join("nameless");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join(MANIFEST_FILE_NAME), "[lib]\n").unwrap();

        assert!(matches!(
            walk(root.path(), &["nameless"]),
            Err(Error::DependencyNotAPackage { path }) if path == directory,
        ));
    }
}

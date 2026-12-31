//! The path dependencies reached from a consumer.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ccpm_core::Target;
use ccpm_manifest::{Dependency, Library, Manifest, Package};
use ccpm_workspace::MANIFEST_FILE_NAME;

use crate::error::{Error, Result};

/// A package reached from the consumer through path dependencies.
pub(super) struct PathPackage {
    /// The package's `[package]` table.
    pub package: Package,
    /// The directory holding the package's manifest.
    pub directory: PathBuf,
    /// The package's `[lib]` table, absent when it has nothing to build.
    pub library: Option<Library>,
    /// Indices of the packages its own manifest depends on by path.
    dependencies: Vec<usize>,
}

/// The path dependencies of a consumer, transitively.
pub(super) struct PathDependencies {
    /// Each package once, in the order the walk first reaches it.
    pub packages: Vec<PathPackage>,
    /// Indices into `packages`, each before the indices of the packages it depends on.
    pub link_order: Vec<usize>,
    /// Directories left out because an earlier one declares the same package name.
    pub shadowed: Vec<ShadowedDirectory>,
}

/// A package directory left out of the build.
pub(super) struct ShadowedDirectory {
    /// Index into `packages` of the package built under the same name.
    pub built: usize,
    /// The directory that is not built.
    pub directory: PathBuf,
}

impl PathDependencies {
    /// The include directories every library exports, in walk order.
    pub(super) fn include_dirs(&self) -> Vec<PathBuf> {
        self.exports_of(0..self.packages.len())
    }

    /// The include directories every library exports, ordered for compiling one package.
    ///
    /// The package's own come first, then those of its dependencies, then the others.
    pub(super) fn include_dirs_for(&self, index: usize) -> Vec<PathBuf> {
        let reached = self.reached_from(index);
        let others = (0..self.packages.len())
            .filter(|other| *other != index && !reached.contains(other));
        let order = std::iter::once(index)
            .chain(reached.iter().copied())
            .chain(others);
        self.exports_of(order)
    }

    /// Indices of every package one package depends on, transitively.
    fn reached_from(&self, index: usize) -> BTreeSet<usize> {
        let mut reached = BTreeSet::new();
        let mut pending = vec![index];
        while let Some(current) = pending.pop() {
            for &dependency in &self.packages[current].dependencies {
                if reached.insert(dependency) {
                    pending.push(dependency);
                }
            }
        }
        reached.remove(&index);
        reached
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

/// The walk over a consumer's path dependencies for one target.
pub(super) struct PathGraph<'a> {
    target: &'a Target,
    /// Package name to index into `packages`.
    visited: BTreeMap<String, usize>,
    packages: Vec<PathPackage>,
    /// Indices into `packages`, each after the indices of the packages it depends on.
    finished: Vec<usize>,
    shadowed: Vec<ShadowedDirectory>,
}

impl<'a> PathGraph<'a> {
    /// Every path dependency of `manifest`, transitively, each package name once.
    pub(super) fn walk(
        manifest: &Manifest,
        manifest_dir: &Path,
        target: &'a Target,
    ) -> Result<PathDependencies> {
        let mut graph = PathGraph {
            target,
            visited: BTreeMap::new(),
            packages: Vec::new(),
            finished: Vec::new(),
            shadowed: Vec::new(),
        };
        graph.visit(manifest, manifest_dir)?;
        // A static linker reads each archive once, so a shared package follows all of its users.
        graph.finished.reverse();
        Ok(PathDependencies {
            packages: graph.packages,
            link_order: graph.finished,
            shadowed: graph.shadowed,
        })
    }

    /// Record the path dependencies of one manifest, then theirs.
    ///
    /// Returns the indices of the manifest's own path dependencies.
    fn visit(&mut self, manifest: &Manifest, manifest_dir: &Path) -> Result<Vec<usize>> {
        let mut direct = Vec::new();
        for dependency in manifest.dependencies_for(self.target).values() {
            let Dependency::Path(path_dependency) = dependency else {
                continue;
            };
            let directory = manifest_dir.join(&path_dependency.path);
            let dependency_manifest = Manifest::from_path(directory.join(MANIFEST_FILE_NAME))?;
            let package = dependency_manifest.package.clone().ok_or_else(|| {
                Error::DependencyNotAPackage {
                    path: directory.clone(),
                }
            })?;
            if let Some(&index) = self.visited.get(&package.name) {
                if canonical(&directory)? != canonical(&self.packages[index].directory)? {
                    self.shadowed.push(ShadowedDirectory {
                        built: index,
                        directory,
                    });
                }
                direct.push(index);
                continue;
            }
            let index = self.packages.len();
            self.visited.insert(package.name.clone(), index);
            self.packages.push(PathPackage {
                package,
                directory: directory.clone(),
                library: dependency_manifest.lib.clone(),
                dependencies: Vec::new(),
            });
            self.packages[index].dependencies = self.visit(&dependency_manifest, &directory)?;
            self.finished.push(index);
            direct.push(index);
        }
        Ok(direct)
    }
}

/// The one spelling of an existing directory, to tell two paths to it from two directories.
fn canonical(directory: &Path) -> Result<PathBuf> {
    fs::canonicalize(directory).map_err(|source| Error::Io {
        path: directory.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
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
        PathGraph::walk(&consumer, root, &Target::new("switch").unwrap())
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
    fn a_package_searches_itself_then_its_dependencies_then_the_others() {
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
        assert_eq!(includes.len(), 3);
        assert!(includes[0].ends_with("beta/include"));
        assert!(includes[1].ends_with("delta/include"));
        assert!(includes[2].ends_with("alpha/include"));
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

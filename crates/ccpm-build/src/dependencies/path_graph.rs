//! The path dependencies reached from a consumer.

use std::collections::BTreeSet;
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
}

/// The walk over a consumer's path dependencies for one target.
pub(super) struct PathGraph<'a> {
    target: &'a Target,
    visited: BTreeSet<String>,
    packages: Vec<PathPackage>,
}

impl<'a> PathGraph<'a> {
    /// Every path dependency of `manifest`, transitively, each package name once.
    ///
    /// A package precedes the dependencies first reached through it.
    pub(super) fn walk(
        manifest: &Manifest,
        manifest_dir: &Path,
        target: &'a Target,
    ) -> Result<Vec<PathPackage>> {
        let mut graph = PathGraph {
            target,
            visited: BTreeSet::new(),
            packages: Vec::new(),
        };
        graph.visit(manifest, manifest_dir)?;
        Ok(graph.packages)
    }

    /// Record the path dependencies of one manifest, then theirs.
    fn visit(&mut self, manifest: &Manifest, manifest_dir: &Path) -> Result<()> {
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
            if !self.visited.insert(package.name.clone()) {
                continue;
            }
            self.packages.push(PathPackage {
                package,
                directory: directory.clone(),
                library: dependency_manifest.lib.clone(),
            });
            self.visit(&dependency_manifest, &directory)?;
        }
        Ok(())
    }
}

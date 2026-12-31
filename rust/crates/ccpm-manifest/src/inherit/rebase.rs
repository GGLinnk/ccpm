//! Rewriting the paths of a workspace root for the manifest of a member.

use std::path::Path;

use crate::manifest::{Dependency, TargetSpec, Targets};

/// A dependency declared at `root`, as the manifest in `directory` would declare it.
///
/// Only a path dependency changes: its path becomes relative to `directory`.
pub(super) fn rebased_dependency(
    dependency: &Dependency,
    root: &Path,
    directory: &Path,
) -> Dependency {
    let mut rebased = dependency.clone();
    if let Dependency::Path(path) = &mut rebased {
        let target = root.join(&path.path);
        // Another drive has no relative spelling, and keeps the whole path.
        path.path = pathdiff::diff_paths(&target, directory).unwrap_or(target);
        if path.path.as_os_str().is_empty() {
            path.path = ".".into();
        }
    }
    rebased
}

/// The targets declared at `root`, as the manifest in `directory` would declare them.
pub(super) fn rebased_targets(targets: &Targets, root: &Path, directory: &Path) -> Targets {
    let mut rebased = targets.clone();
    for spec in rebased.0.values_mut() {
        if let TargetSpec::Detailed(config) = spec {
            for dependency in config.dependencies.values_mut() {
                *dependency = rebased_dependency(dependency, root, directory);
            }
        }
    }
    rebased
}

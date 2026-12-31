//! What a project depends on for one target and backend.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use ccpm_backend::PackageBackend;
use ccpm_core::{BackendKind, Target};
use ccpm_manifest::{Dependency, LockedSource, Lockfile, Manifest, PathDependency};
use ccpm_workspace::{LoadedPackage, Project};

use crate::error::Result;
use crate::plan::path_directories;

/// Resolve what a project depends on for one target, through one backend.
///
/// A workspace resolves every member the backend builds for the target, whatever is selected.
/// Its members are listed in the lockfile, and its paths are relative to its root.
/// What `held` locks is kept, as [`ccpm_resolver::resolve`] does.
///
/// # Errors
///
/// The failures of [`ccpm_resolver::resolve`].
pub fn resolve_project(
    project: &Project,
    target: &Target,
    package_backend: &dyn PackageBackend,
    held: &Lockfile,
) -> Result<Lockfile> {
    walk_project(
        project,
        target,
        &package_backend.kind(),
        |manifest, directory| {
            ccpm_resolver::resolve(manifest, directory, target, package_backend, held)
        },
    )
}

/// What `held` records of what a project depends on for one target and backend.
pub(super) fn recorded_graph(
    project: &Project,
    target: &Target,
    backend: &BackendKind,
    held: &Lockfile,
) -> Result<Lockfile> {
    walk_project(project, target, backend, |manifest, directory| {
        ccpm_resolver::resolve_from_lock(manifest, directory, target, held)
    })
}

/// Walk from what `backend` builds of a project for `target`, spelling paths from its root.
fn walk_project(
    project: &Project,
    target: &Target,
    backend: &BackendKind,
    walk: impl FnOnce(&Manifest, &Path) -> ccpm_resolver::Result<Lockfile>,
) -> Result<Lockfile> {
    if project.workspace().is_none() {
        let package = &project.members()[0];
        return Ok(walk(package.manifest(), package.root())?);
    }
    let members = Manifest {
        dependencies: members_of(project, target, backend),
        ..Manifest::default()
    };
    let mut lockfile = walk(&members, project.root())?;
    let directories = path_directories(&members.dependencies, project.root(), target)?;
    for locked in &mut lockfile.packages {
        if let LockedSource::Path { path } = &mut locked.source
            && let Some(directory) = directories.get(&locked.name)
        {
            *path = seen_from(project.root(), directory).into();
        }
    }
    Ok(lockfile)
}

/// Each member `backend` builds for `target`, as a dependency on its directory.
///
/// A member with no `[targets]` is built by whichever backend builds its consumers.
fn members_of(
    project: &Project,
    target: &Target,
    backend: &BackendKind,
) -> BTreeMap<String, Dependency> {
    let built = |member: &&LoadedPackage| {
        member.targets().is_empty() || member.backend_for(target, Some(backend)).is_some()
    };
    project
        .members()
        .iter()
        .filter(built)
        .map(|member| {
            let dependency = Dependency::Path(PathDependency {
                path: member.root().to_path_buf(),
                links: None,
            });
            (member.name().to_owned(), dependency)
        })
        .collect()
}

/// The path of `directory` from `root`, with `/` between its components on every host.
fn seen_from(root: &Path, directory: &Path) -> String {
    // Another drive has no relative spelling, and keeps the whole path.
    let Some(relative) = pathdiff::diff_paths(directory, root) else {
        return directory.display().to_string();
    };
    let components: Vec<_> = relative
        .components()
        .map(Component::as_os_str)
        .map(|component| component.to_string_lossy())
        .collect();
    if components.is_empty() {
        ".".to_owned()
    } else {
        components.join("/")
    }
}

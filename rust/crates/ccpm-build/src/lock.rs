//! The one lockfile of a project.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use ccpm_backend::PackageBackend;
use ccpm_core::{BackendKind, Target};
use ccpm_manifest::{Dependency, LockedPackage, LockedSource, Lockfile, Manifest, PathDependency};
use ccpm_workspace::{LoadedPackage, Project};

use crate::error::{Error, Result};
use crate::plan::path_directories;

/// The name of the lockfile, at the root of a project.
const LOCKFILE_NAME: &str = "ccpm.lock";

/// Resolve what a project depends on for one target, through one backend.
///
/// A workspace resolves every member the backend builds for the target, whatever is selected.
/// Its members are listed in the lockfile, and its paths are relative to its root.
///
/// # Errors
///
/// The failures of [`ccpm_resolver::resolve`].
pub fn resolve_project(
    project: &Project,
    target: &Target,
    package_backend: &dyn PackageBackend,
) -> Result<Lockfile> {
    if project.workspace().is_none() {
        let package = &project.members()[0];
        return Ok(ccpm_resolver::resolve(
            package.manifest(),
            package.root(),
            target,
            package_backend,
        )?);
    }
    let members = Manifest {
        dependencies: members_of(project, target, &package_backend.kind()),
        ..Manifest::default()
    };
    let mut lockfile = ccpm_resolver::resolve(&members, project.root(), target, package_backend)?;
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

/// One lockfile holding every package of several, each once.
pub fn merge_lockfiles(lockfiles: impl IntoIterator<Item = Lockfile>) -> Lockfile {
    let mut packages: Vec<LockedPackage> = Vec::new();
    for package in lockfiles.into_iter().flat_map(|lockfile| lockfile.packages) {
        if !packages.contains(&package) {
            packages.push(package);
        }
    }
    packages.sort_by(|left, right| (&left.name, &left.version).cmp(&(&right.name, &right.version)));
    Lockfile {
        packages,
        ..Lockfile::default()
    }
}

/// Write the lockfile of a project at its root.
///
/// # Errors
///
/// The file cannot be written.
pub fn write_lockfile(project: &Project, lockfile: &Lockfile) -> Result<()> {
    lockfile
        .write_to_path(project.root().join(LOCKFILE_NAME))
        .map_err(Error::from)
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

//! What a project depends on for one target and backend.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use ccpm_backend::PackageBackend;
use ccpm_core::{BackendKind, Target};
use ccpm_manifest::{Dependency, LockedSource, Lockfile, Manifest, PathDependency};
use ccpm_resolver::{ActiveFeatures, FeatureRequest, GraphFeatures, activate};
use ccpm_workspace::{LoadedPackage, Project};

use crate::error::Result;
use crate::lock::feature_roots;
use crate::plan::path_directories;

/// Resolve what a project depends on for one target, through one backend.
///
/// A workspace resolves every member the backend builds for the target, whatever is selected.
/// Its members are listed in the lockfile, and its paths are relative to its root.
/// Every feature of those members is in the graph, so the lockfile holds for any of them.
/// What `held` locks is kept, as [`ccpm_resolver::resolve`] does.
/// Only what `needed` builds has to be available, everything when it is none.
///
/// # Errors
///
/// The failures of [`ccpm_resolver::resolve`].
pub fn resolve_project(
    project: &Project,
    target: &Target,
    package_backend: &dyn PackageBackend,
    held: &Lockfile,
    needed: Option<&ActiveFeatures>,
) -> Result<Lockfile> {
    walk_project(
        project,
        target,
        &package_backend.kind(),
        |manifest, directory, locked| {
            let features = GraphFeatures {
                locked: Some(locked),
                needed,
            };
            ccpm_resolver::resolve(
                manifest,
                directory,
                target,
                package_backend,
                held,
                &features,
            )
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
    walk_project(project, target, backend, |manifest, directory, locked| {
        ccpm_resolver::resolve_from_lock(manifest, directory, target, held, Some(locked))
    })
}

/// Walk from what `backend` builds of a project for `target`, spelling paths from its root.
///
/// The walk is given the activation of every feature of what it starts from.
fn walk_project(
    project: &Project,
    target: &Target,
    backend: &BackendKind,
    walk: impl FnOnce(&Manifest, &Path, &ActiveFeatures) -> ccpm_resolver::Result<Lockfile>,
) -> Result<Lockfile> {
    let built = built_by(project, target, backend);
    let locked = activate(&feature_roots(&built), target, &FeatureRequest::all())?;
    if project.workspace().is_none() {
        let package = &project.members()[0];
        return Ok(walk(package.manifest(), package.root(), &locked)?);
    }
    let members = Manifest {
        dependencies: as_dependencies(&built),
        ..Manifest::default()
    };
    let mut lockfile = walk(&members, project.root(), &locked)?;
    let directories = path_directories(&members.dependencies, project.root(), target, &locked)?;
    for locked in &mut lockfile.packages {
        if let LockedSource::Path { path } = &mut locked.source
            && let Some(directory) = directories.get(&locked.name)
        {
            *path = seen_from(project.root(), directory).into();
        }
    }
    Ok(lockfile)
}

/// Each member `backend` builds for `target`, a lone package being built by any.
///
/// A member with no `[targets]` is built by whichever backend builds its consumers.
fn built_by<'a>(
    project: &'a Project,
    target: &Target,
    backend: &BackendKind,
) -> Vec<&'a LoadedPackage> {
    let lone = project.workspace().is_none();
    project
        .members()
        .iter()
        .filter(|member| {
            lone || member.targets().is_empty()
                || member.backend_for(target, Some(backend)).is_some()
        })
        .collect()
}

/// Each of these members as a dependency on its directory.
fn as_dependencies(members: &[&LoadedPackage]) -> BTreeMap<String, Dependency> {
    members
        .iter()
        .map(|member| {
            let dependency = Dependency::Path(PathDependency::new(member.root()));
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

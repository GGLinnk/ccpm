//! Which target and backend each selected package is built with.

use ccpm_core::{BackendKind, Target};
use ccpm_manifest::PackageKind;

use crate::error::{Error, Result};
use crate::loaded_package::LoadedPackage;
use crate::selected::Selected;

/// The packages built for one target by one backend.
#[derive(Debug, Clone)]
pub struct TargetGroup<'a> {
    /// The target built for.
    pub target: Target,
    /// The backend building it.
    pub backend: BackendKind,
    /// The packages built, in the order they were selected, applications first.
    pub packages: Vec<&'a LoadedPackage>,
}

/// Group the selected packages by the target and backend that build each.
///
/// An application takes `target`, else its default target.
/// A library is built for the targets of the applications selected with it.
/// Alone, it takes a target as an application does.
/// Among several packages that were not named, one that does not declare `target` is left out.
///
/// # Errors
///
/// A package has no target to take.
/// A required package does not declare `target`, or a package does not list `backend` for it.
/// [`Error::NothingForTarget`] when every package is left out.
pub fn group_by_target<'a>(
    selected: &Selected<'a>,
    target: Option<&Target>,
    backend: Option<&BackendKind>,
) -> Result<Vec<TargetGroup<'a>>> {
    let required = selected.named || selected.packages.len() == 1;
    let is_application = |package: &&&LoadedPackage| package.package().kind == PackageKind::App;
    let applications = selected.packages.iter().filter(is_application);
    let libraries: Vec<&LoadedPackage> = selected
        .packages
        .iter()
        .filter(|package| !is_application(package))
        .copied()
        .collect();

    let mut groups: Vec<TargetGroup<'a>> = Vec::new();
    for &application in applications {
        if let Some((target, backend)) = own_choice(application, target, backend, required)? {
            join(&mut groups, target, backend, application);
        }
    }
    let followed = !groups.is_empty();
    for library in libraries {
        if followed {
            let mut joined = false;
            for group in &mut groups {
                if library.targets().is_empty() || library.targets().get(&group.target).is_some() {
                    group.packages.push(library);
                    joined = true;
                }
            }
            if !joined {
                let target = groups[0].target.clone();
                if selected.named {
                    return Err(Error::TargetNotDeclared {
                        package: library.name().to_owned(),
                        target,
                    });
                }
                tracing::warn!(
                    package = %library.name(),
                    "left out: it declares none of the targets built",
                );
            }
        } else if let Some((target, backend)) = own_choice(library, target, backend, required)? {
            join(&mut groups, target, backend, library);
        }
    }

    match (groups.is_empty(), target) {
        (true, Some(target)) => Err(Error::NothingForTarget {
            target: target.clone(),
        }),
        _ => Ok(groups),
    }
}

/// The target and backend a package takes on its own, none when it is left out.
fn own_choice(
    package: &LoadedPackage,
    target: Option<&Target>,
    backend: Option<&BackendKind>,
    required: bool,
) -> Result<Option<(Target, BackendKind)>> {
    let name = || package.name().to_owned();
    let target = match target {
        Some(target) => target,
        None => package
            .default_target()
            .ok_or_else(|| Error::NoTarget { package: name() })?,
    };
    // A library with no `[targets]` is built by whichever backend is named.
    if package.targets().is_empty()
        && package.package().kind == PackageKind::Lib
        && let Some(backend) = backend
    {
        return Ok(Some((target.clone(), backend.clone())));
    }
    if package.targets().get(target).is_none() {
        if required {
            return Err(Error::TargetNotDeclared {
                package: name(),
                target: target.clone(),
            });
        }
        tracing::warn!(
            package = %package.name(),
            %target,
            "left out: it does not declare the target",
        );
        return Ok(None);
    }
    match package.backend_for(target, backend) {
        Some(chosen) => Ok(Some((target.clone(), chosen))),
        None => Err(match backend {
            Some(backend) => Error::BackendNotCandidate {
                package: name(),
                target: target.clone(),
                backend: backend.clone(),
            },
            None => Error::NoBackend {
                package: name(),
                target: target.clone(),
            },
        }),
    }
}

/// Add a package to the group of its target and backend.
fn join<'a>(
    groups: &mut Vec<TargetGroup<'a>>,
    target: Target,
    backend: BackendKind,
    package: &'a LoadedPackage,
) {
    let found = groups
        .iter_mut()
        .find(|group| group.target == target && group.backend == backend);
    match found {
        Some(group) => group.packages.push(package),
        None => groups.push(TargetGroup {
            target,
            backend,
            packages: vec![package],
        }),
    }
}

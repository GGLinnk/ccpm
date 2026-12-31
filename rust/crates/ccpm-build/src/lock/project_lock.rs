//! Bringing the lockfile of a project up to what it depends on.

use std::collections::BTreeSet;

use ccpm_manifest::{LockedPackage, Lockfile};

use crate::error::{Error, Result};
use crate::lock::constants::LOCKFILE_NAME;
use crate::lock::merge::merge_lockfiles;
use crate::lock::retention::retained;
use crate::lock::stored::write_lockfile;
use crate::lock::{
    LockOutcome, LockRequest, LockWrite, LockedVersions, read_lockfile, resolve_project,
};

/// Resolve the builds of a request and record them in the lockfile of the project.
///
/// The entries of the targets and members the request does not resolve are kept.
/// A lockfile that already records the same is left untouched, byte for byte.
///
/// # Errors
///
/// The lockfile cannot be read or written, or the failures of [`resolve_project`].
/// [`Error::LockfileMissing`] and [`Error::LockfileOutdated`] when it may not be written.
pub fn lock_project(request: &LockRequest<'_>) -> Result<LockOutcome> {
    let project = request.project;
    let recorded = read_lockfile(project)?.map(|lockfile| merge_lockfiles([lockfile]));
    let nothing = Lockfile::default();
    let previous = recorded.as_ref().unwrap_or(&nothing);
    let held = match request.versions {
        LockedVersions::Keep => previous,
        LockedVersions::Move => &nothing,
    };

    let resolutions: Vec<Lockfile> = request
        .targets
        .iter()
        .map(|build| resolve_project(project, &build.target, build.packages, held, build.needed))
        .collect::<Result<_>>()?;
    let live = merge_lockfiles(resolutions.iter().cloned());
    let resolved = request
        .targets
        .iter()
        .map(|build| (build.target.clone(), build.packages.kind()))
        .collect();
    let kept = retained(project, previous, &resolved, &live);
    let lockfile = merge_lockfiles([live, kept]);

    let path = project.root().join(LOCKFILE_NAME);
    let written = match (&recorded, request.write) {
        (Some(recorded), _) if *recorded == lockfile => false,
        (None, LockWrite::Refused) => return Err(Error::LockfileMissing { path }),
        (Some(recorded), LockWrite::Refused) => {
            return Err(Error::LockfileOutdated {
                path,
                packages: differing(recorded, &lockfile),
            });
        }
        (_, LockWrite::Allowed) => {
            write_lockfile(project, &lockfile)?;
            tracing::info!(
                path = %path.display(),
                packages = lockfile.packages.len(),
                "lockfile written",
            );
            true
        }
    };
    Ok(LockOutcome {
        resolutions,
        lockfile,
        written,
    })
}

/// The names of the packages recorded in only one of two lockfiles, or otherwise in each.
fn differing(recorded: &Lockfile, resolved: &Lockfile) -> Vec<String> {
    let only_in = |these: &[LockedPackage], those: &[LockedPackage]| {
        these
            .iter()
            .filter(|package| !those.contains(package))
            .map(|package| package.name.clone())
            .collect::<Vec<_>>()
    };
    let names: BTreeSet<String> = only_in(&recorded.packages, &resolved.packages)
        .into_iter()
        .chain(only_in(&resolved.packages, &recorded.packages))
        .collect();
    names.into_iter().collect()
}

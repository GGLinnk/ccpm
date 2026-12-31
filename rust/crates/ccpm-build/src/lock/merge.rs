//! Several lockfiles as one.

use ccpm_manifest::{LockedPackage, Lockfile};

/// One lockfile holding every package of several, each once.
///
/// Packages are in order of name and version, then of the rest of what each records.
pub(super) fn merge_lockfiles(lockfiles: impl IntoIterator<Item = Lockfile>) -> Lockfile {
    let mut packages: Vec<LockedPackage> = Vec::new();
    for package in lockfiles.into_iter().flat_map(|lockfile| lockfile.packages) {
        if !packages.contains(&package) {
            packages.push(package);
        }
    }
    packages.sort();
    Lockfile {
        packages,
        ..Lockfile::default()
    }
}

//! Several lockfiles as one.

use ccpm_manifest::{LockedPackage, Lockfile};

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

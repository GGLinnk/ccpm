//! Why a package source cannot serve what the lockfile records.

/// A locked registry package the package source cannot serve as recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LockedPackageUnavailable {
    /// The source offers another version than the locked one.
    #[error(
        "{package}: ccpm.lock holds {}, but the package source offers only {offered}",
        .locked.join(" and ")
    )]
    VersionMoved {
        /// The full package name.
        package: String,
        /// The versions the lockfile holds, one for each source that gave it one.
        locked: Vec<String>,
        /// The version the source currently offers.
        offered: String,
    },

    /// The source offers the package at no version.
    #[error(
        "{package}: ccpm.lock holds {}, but the package source no longer offers the package",
        .locked.join(" and ")
    )]
    Withdrawn {
        /// The full package name.
        package: String,
        /// The versions the lockfile holds.
        locked: Vec<String>,
    },

    /// The source offers the locked version with another content.
    #[error(
        "{package} {version}: ccpm.lock records the checksum {locked}, \
         but the package source now gives {offered}"
    )]
    ChecksumChanged {
        /// The full package name.
        package: String,
        /// The version both hold.
        version: String,
        /// The checksum the lockfile records.
        locked: String,
        /// The checksum the source currently gives.
        offered: String,
    },
}

impl LockedPackageUnavailable {
    /// The full name of the package.
    pub fn package(&self) -> &str {
        match self {
            LockedPackageUnavailable::VersionMoved { package, .. }
            | LockedPackageUnavailable::Withdrawn { package, .. }
            | LockedPackageUnavailable::ChecksumChanged { package, .. } => package,
        }
    }
}

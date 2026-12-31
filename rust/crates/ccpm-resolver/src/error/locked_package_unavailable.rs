//! Why a locked package can be had neither installed nor from its source.

/// A locked registry package neither an installed copy nor the package source gives as recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LockedPackageUnavailable {
    /// The source offers another version than the locked one.
    #[error(
        "{package}: ccpm.lock holds {}, but the package source offers only {offered}{}",
        .locked.join(" and "),
        held(.installed)
    )]
    VersionMoved {
        /// The full package name.
        package: String,
        /// The versions the lockfile holds, one for each source that gave it one.
        locked: Vec<String>,
        /// The version the source currently offers.
        offered: String,
        /// The installed version, none when the package is not installed.
        installed: Option<String>,
    },

    /// The source offers the package at no version.
    #[error(
        "{package}: ccpm.lock holds {}, but the package source no longer offers the package{}",
        .locked.join(" and "),
        held(.installed)
    )]
    Withdrawn {
        /// The full package name.
        package: String,
        /// The versions the lockfile holds.
        locked: Vec<String>,
        /// The installed version, none when the package is not installed.
        installed: Option<String>,
    },

    /// The source offers the locked version with another content.
    #[error(
        "{package} {version}: ccpm.lock records the checksum {locked}, \
         but the package source now gives {offered}{}",
        held(.installed)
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
        /// The installed version, none when the package is not installed.
        installed: Option<String>,
    },
}

/// What is installed, as the end of a sentence.
fn held(installed: &Option<String>) -> String {
    match installed {
        Some(version) => format!(", and {version} is installed"),
        None => ", and no version is installed".to_owned(),
    }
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

//! An installed package a build installs another copy over.

use std::fmt;

use ccpm_backend::PinnedPackage;

/// An installed package replaced by the one the lockfile locks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// The copy that is installed.
    pub installed: PinnedPackage,
    /// The package installed over it.
    pub locked: PinnedPackage,
}

impl fmt::Display for Replacement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Replacement { installed, locked } = self;
        if installed.version == locked.version {
            return write!(
                formatter,
                "another copy of {} {} is installed, and is replaced by the locked one",
                installed.name, installed.version,
            );
        }
        write!(
            formatter,
            "{} {} is installed, and is replaced by the locked {}",
            installed.name, installed.version, locked.version,
        )
    }
}

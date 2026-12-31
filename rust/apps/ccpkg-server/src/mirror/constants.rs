//! The constants of the mirror.

/// The base URL devkitPro serves its package repositories from.
pub(super) const DEVKITPRO_BASE: &str = "https://pkg.devkitpro.org/packages";

/// The devkitPro repository mirrored into `ccpkg`: the shared library repo.
pub(super) const DEVKITPRO_REPOSITORY: &str = "dkp-libs";

/// The directory of the data directory a mirror run works in.
pub const SCRATCH_DIRECTORY: &str = ".mirror-scratch";

/// The requirement a mirrored dependency is recorded with: pacman keeps one version of each.
pub(super) const ANY_VERSION: &str = "*";

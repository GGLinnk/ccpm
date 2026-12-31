//! Mirroring devkitPro packages into a ccpkg registry.
//!
//! devkitPro's pacman repository keeps only the current version of each package.
//! Running this mirror repeatedly accumulates every version into the `ccpkg` index,
//! since published versions are never removed once recorded.

mod args;
mod constants;
mod error;
mod package_failure;
mod packages;
mod report;
mod run;
mod settings;

pub use args::MirrorArgs;
pub use constants::SCRATCH_DIRECTORY;
#[cfg(test)]
pub use error::PackageError;
#[cfg(test)]
pub use package_failure::PackageFailure;
pub use report::MirrorReport;
pub use run::mirror;
pub use settings::MirrorSettings;

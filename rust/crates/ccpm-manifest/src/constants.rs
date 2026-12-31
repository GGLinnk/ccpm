//! The constants of the crate.

/// The mode a new file is created with, of which the umask takes its part.
#[cfg(unix)]
pub(crate) const NEW_FILE_MODE: u32 = 0o666;

/// The manifest file name ccpm looks for in a project directory.
pub const MANIFEST_FILE_NAME: &str = "ccpm.toml";

/// The name of the dependency table of a manifest.
pub(crate) const DEPENDENCIES: &str = "dependencies";

/// The name of the features table of a manifest.
pub(crate) const FEATURES: &str = "features";

/// The name of the targets table of a manifest.
pub(crate) const TARGETS: &str = "targets";

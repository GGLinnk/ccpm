//! The values of the settings unless configured otherwise, and the bounds of what is published.

/// The address the server binds.
pub(crate) const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

/// The registry data directory.
pub(crate) const DEFAULT_DATA_DIRECTORY: &str = "ccpkg-data";

/// How log records are rendered.
pub(crate) const DEFAULT_LOG_FORMAT: &str = "human";

/// Longest version, in bytes.
///
/// With the longest package name, an archive and its temporary file stay under 255 bytes.
pub(crate) const MAX_VERSION_BYTES: usize = 64;

/// Longest requirement a dependency is declared with, in bytes.
pub(crate) const MAX_REQUIREMENT_BYTES: usize = 128;

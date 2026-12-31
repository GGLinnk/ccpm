//! The bounds of what a client sends.

use ccpm_http::ByteLimit;

/// Largest publish request accepted unless configured otherwise.
///
/// A publish carries its archive in base64, so archives of 90 MiB fit.
pub(crate) const DEFAULT_MAX_PUBLISH_BODY: ByteLimit = ByteLimit::new(128 * 1024 * 1024);

/// Longest version, in bytes.
///
/// With the longest package name, an archive and its temporary file stay under 255 bytes.
pub(crate) const MAX_VERSION_BYTES: usize = 64;

/// Longest requirement a dependency is declared with, in bytes.
pub(crate) const MAX_REQUIREMENT_BYTES: usize = 128;

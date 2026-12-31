//! The limits of publishing unless configured otherwise.

use ccpm_http::ByteLimit;

/// Largest publish request accepted.
///
/// A publish carries its archive in base64, so archives of 90 MiB fit.
pub(super) const DEFAULT_MAX_PUBLISH_BODY: ByteLimit = ByteLimit::new(128 * 1024 * 1024);

/// Most publishes decoded at once.
pub(super) const DEFAULT_MAX_CONCURRENT_PUBLISHES: usize = 2;

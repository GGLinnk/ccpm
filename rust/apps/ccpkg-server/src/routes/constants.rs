//! The fixed values of the HTTP interface.

/// The content type of a text answer.
pub(super) const TEXT_CONTENT_TYPE: &str = "text/plain; charset=UTF-8";

/// The content type of a JSON answer.
pub(super) const JSON_CONTENT_TYPE: &str = "application/json";

/// The size of each piece an archive is sent in, in bytes.
pub(super) const ARCHIVE_CHUNK_BYTES: usize = 64 * 1024;

/// The unit a retry delay is told to a client in.
pub(super) const SECONDS_PER_MINUTE: u64 = 60;

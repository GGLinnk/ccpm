//! The format a `ccpm.lock` file declares.

use serde::Deserialize;

/// The one field every lockfile format holds, read whatever else the file holds.
#[derive(Deserialize)]
pub(super) struct FormatHeader {
    /// Lockfile format version.
    pub(super) version: u32,
}

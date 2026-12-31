//! The `ccpm.lock` lockfile schema.

mod locked_package;
mod locked_source;

pub use locked_package::LockedPackage;
pub use locked_source::LockedSource;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::toml_io;

/// The lockfile format version written by this build of ccpm.
pub const LOCKFILE_VERSION: u32 = 1;

/// A resolved `ccpm.lock` lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lockfile {
    /// Lockfile format version.
    pub version: u32,
    /// Resolved packages, one `[[package]]` array-of-tables entry each.
    #[serde(default, rename = "package", skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<LockedPackage>,
}

impl Default for Lockfile {
    fn default() -> Self {
        Lockfile {
            version: LOCKFILE_VERSION,
            packages: Vec::new(),
        }
    }
}

impl Lockfile {
    /// Parse a lockfile from TOML text.
    pub fn from_toml_str(text: &str) -> Result<Self> {
        toml_io::parse_str(text)
    }

    /// Read and parse a lockfile from a file.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        toml_io::read_file(path.as_ref())
    }

    /// Serialize the lockfile to TOML text.
    pub fn to_toml_string(&self) -> Result<String> {
        toml_io::to_string(self)
    }

    /// Serialize the lockfile and write it to a file.
    pub fn write_to_path(&self, path: impl AsRef<Path>) -> Result<()> {
        toml_io::write_file(self, path.as_ref())
    }
}

//! The content of a `ccpm.lock` file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::lockfile::constants::LOCKFILE_VERSION;
use crate::lockfile::format_header::FormatHeader;
use crate::lockfile::locked_package::LockedPackage;
use crate::toml_io;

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
    ///
    /// # Errors
    ///
    /// The file cannot be read or does not parse.
    /// [`Error::UnsupportedLockfileVersion`] when it has another format than [`LOCKFILE_VERSION`].
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text = toml_io::read_text(path)?;
        // The format is read first: another one may hold what this one refuses.
        let header: FormatHeader = toml_io::parse_file(&text, path)?;
        if header.version != LOCKFILE_VERSION {
            return Err(Error::UnsupportedLockfileVersion {
                path: path.to_path_buf(),
                found: header.version,
                supported: LOCKFILE_VERSION,
            });
        }
        toml_io::parse_file(&text, path)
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

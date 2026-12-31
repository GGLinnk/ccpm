//! Why one package was not mirrored.

use crate::validate::InputError;

/// A package that could not be mirrored.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PackageError {
    /// The registry cannot store what the repository database says of the package.
    #[error("the registry cannot store the package")]
    Refused(#[source] InputError),

    /// The registry holds the name with another letter case.
    #[error("the package is already published as {existing}")]
    NameTaken {
        /// The name as published.
        existing: String,
    },

    /// The archive could not be downloaded.
    #[error("downloading the archive failed")]
    Download(#[source] ccpm_pacman::Error),

    /// The downloaded archive did not hash to the checksum the database lists.
    #[error("the database lists {expected}, the download hashes to {computed}")]
    Checksum {
        /// The checksum the database advertised.
        expected: String,
        /// The checksum the downloaded archive hashed to.
        computed: String,
    },

    /// The registry storage failed.
    #[error("storing the package failed")]
    Storage(#[source] crate::error::Error),
}

impl PackageError {
    /// Whether the same run made again would fail the same way.
    pub fn is_lasting(&self) -> bool {
        matches!(self, Self::Refused(_) | Self::NameTaken { .. })
    }
}

//! Error type for dkpm-toolchain.

use std::path::PathBuf;

/// An error produced while discovering a devkitPro installation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The devkitPro install root does not exist or is not a directory.
    #[error("devkitPro not found: {searched} is not a directory")]
    DevkitproNotFound {
        /// The path that was searched.
        searched: PathBuf,
    },

    /// The user home directory could not be determined.
    #[error("could not determine the home directory for the devkitPro toolchain")]
    NoHomeDirectory,
}

/// Result alias for fallible dkpm-toolchain operations.
pub type Result<T> = core::result::Result<T, Error>;

//! Error type for ccpm-core.

/// An error produced while parsing or constructing a core ccpm value.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A string is not a valid build-target identifier.
    #[error("invalid target identifier: {value:?}")]
    InvalidTarget {
        /// The rejected identifier.
        value: String,
    },

    /// A string did not name any known source language.
    #[error("unknown language: {value:?}")]
    UnknownLanguage {
        /// The unrecognized input.
        value: String,
    },

    /// A string did not name any known C or C++ language standard.
    #[error("unknown language standard: {value:?}")]
    UnknownStandard {
        /// The unrecognized input.
        value: String,
    },

    /// A string did not name any known build profile.
    #[error("unknown build profile: {value:?}")]
    UnknownProfile {
        /// The unrecognized input.
        value: String,
    },

    /// A string is not a valid build-backend identifier.
    #[error("invalid build-backend identifier: {value:?}")]
    InvalidBackend {
        /// The rejected identifier.
        value: String,
    },

    /// A string was not a valid semantic version.
    #[error("invalid semantic version: {value:?}")]
    InvalidVersion {
        /// The input that failed to parse.
        value: String,
        /// The underlying semver parse failure.
        #[source]
        source: semver::Error,
    },

    /// A string was not a valid version requirement.
    #[error("invalid version requirement {value:?}: {reason}")]
    InvalidVersionRequirement {
        /// The input that failed to parse.
        value: String,
        /// What made the requirement invalid.
        reason: &'static str,
    },
}

/// Result alias for fallible ccpm-core operations.
pub type Result<T> = core::result::Result<T, Error>;

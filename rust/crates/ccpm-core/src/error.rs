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

/// Render an error together with its full source chain.
pub fn error_chain(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_lists_every_cause_in_order() {
        let cause = semver::Version::parse("x").unwrap_err();
        let shown = cause.to_string();
        let error = Error::InvalidVersion {
            value: "x".to_owned(),
            source: cause,
        };

        assert_eq!(
            error_chain(&error),
            format!("invalid semantic version: \"x\": {shown}"),
        );
    }
}

//! Semantic version newtype.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A semantic version as carried by `ccpm.toml` and `ccpm.lock`.
///
/// Wraps [`semver::Version`] so ccpm owns the public type independently of
/// the parsing crate.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Version(semver::Version);

impl Version {
    /// Parse a semantic version from its string form.
    pub fn parse(value: &str) -> Result<Self, Error> {
        value.parse()
    }

    /// Borrow the wrapped [`semver::Version`].
    pub fn as_semver(&self) -> &semver::Version {
        &self.0
    }

    /// Consume the newtype, yielding the wrapped [`semver::Version`].
    pub fn into_semver(self) -> semver::Version {
        self.0
    }
}

impl From<semver::Version> for Version {
    fn from(inner: semver::Version) -> Self {
        Version(inner)
    }
}

impl FromStr for Version {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        semver::Version::parse(value)
            .map(Version)
            .map_err(|source| Error::InvalidVersion {
                value: value.to_owned(),
                source,
            })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_displays() {
        let version = Version::parse("1.2.3").unwrap();
        assert_eq!(version.to_string(), "1.2.3");
    }

    #[test]
    fn rejects_invalid_version() {
        let err = Version::parse("not-a-version").unwrap_err();
        assert!(matches!(err, Error::InvalidVersion { value, .. } if value == "not-a-version"));
    }

    #[test]
    fn orders_by_precedence() {
        assert!(Version::parse("1.0.0").unwrap() < Version::parse("1.1.0").unwrap());
    }

    #[test]
    fn serde_transparent_string_form() {
        let version = Version::parse("0.3.0").unwrap();
        assert_eq!(serde_json::to_string(&version).unwrap(), "\"0.3.0\"");
        assert_eq!(
            serde_json::from_str::<Version>("\"0.3.0\"").unwrap(),
            version,
        );
    }
}

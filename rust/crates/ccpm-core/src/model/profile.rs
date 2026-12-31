//! Build profiles selecting optimization and debug settings.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A named build profile, as declared under `[profile.*]` in `ccpm.toml`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Profile {
    /// Unoptimized build carrying debug info.
    #[default]
    Dev,
    /// Optimized build.
    Release,
}

impl Profile {
    /// The lowercase identifier used in manifests and target paths.
    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Dev => "dev",
            Profile::Release => "release",
        }
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Profile {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "dev" => Ok(Profile::Dev),
            "release" => Ok(Profile::Release),
            _ => Err(Error::UnknownProfile {
                value: value.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_display_round_trip() {
        for profile in [Profile::Dev, Profile::Release] {
            assert_eq!(profile.to_string().parse::<Profile>().unwrap(), profile);
        }
    }

    #[test]
    fn defaults_to_dev() {
        assert_eq!(Profile::default(), Profile::Dev);
    }

    #[test]
    fn rejects_unknown_profile() {
        let err = "debug".parse::<Profile>().unwrap_err();
        assert!(matches!(err, Error::UnknownProfile { value } if value == "debug"));
    }
}

//! Build target identifiers.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A build target, identified by a short lowercase name.
///
/// The target model is open: devkitPro consoles (`switch`, `3ds`, `wii`,
/// `gba`) are the first targets, but any identifier a toolchain understands
/// is valid. The set of targets is not a closed enumeration, so reaching a
/// new target needs no change to ccpm-core.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Target(String);

impl Target {
    /// Build a target from an identifier.
    ///
    /// The identifier must be non-empty and contain only lowercase ASCII
    /// letters, digits, `-`, and `_`.
    pub fn new(identifier: impl Into<String>) -> Result<Self, Error> {
        let identifier = identifier.into();
        if identifier.is_empty() || !identifier.chars().all(is_identifier_char) {
            return Err(Error::InvalidTarget { value: identifier });
        }
        Ok(Target(identifier))
    }

    /// The target identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Target {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Target::new(value)
    }
}

impl TryFrom<String> for Target {
    type Error = Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Target::new(value)
    }
}

impl From<Target> for String {
    fn from(target: Target) -> Self {
        target.0
    }
}

/// Whether a character is allowed in a target identifier.
fn is_identifier_char(character: char) -> bool {
    character.is_ascii_lowercase()
        || character.is_ascii_digit()
        || character == '-'
        || character == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_console_and_host_identifiers() {
        for identifier in ["switch", "3ds", "wii", "gba", "linux-x86_64"] {
            assert_eq!(Target::new(identifier).unwrap().as_str(), identifier);
        }
    }

    #[test]
    fn rejects_invalid_identifiers() {
        assert!(matches!(Target::new(""), Err(Error::InvalidTarget { .. })));
        assert!(matches!(
            Target::new("Switch"),
            Err(Error::InvalidTarget { .. }),
        ));
        assert!(matches!(
            Target::new("a b"),
            Err(Error::InvalidTarget { .. })
        ));
    }

    #[test]
    fn serde_round_trips_as_a_string() {
        let target = Target::new("switch").unwrap();
        let json = serde_json::to_string(&target).unwrap();
        assert_eq!(json, "\"switch\"");
        assert_eq!(serde_json::from_str::<Target>(&json).unwrap(), target);
    }

    #[test]
    fn serde_rejects_an_invalid_identifier() {
        assert!(serde_json::from_str::<Target>("\"Bad Target\"").is_err());
    }
}

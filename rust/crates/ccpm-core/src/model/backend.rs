//! Build backend selection.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Identifies the backend that executes build, packaging, and debug steps.
///
/// A backend is named, not chosen from a closed set: `native` (devkitPro
/// tooling) and `rust` (the pure-Rust reimplementation) are the built-in
/// names, and a plugin contributes its own. Reaching a new backend needs no
/// change to ccpm-core.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BackendKind(String);

impl BackendKind {
    /// Build a backend identifier.
    ///
    /// The identifier must be non-empty and contain only lowercase ASCII
    /// letters, digits, `-`, and `_`.
    pub fn new(identifier: impl Into<String>) -> Result<Self, Error> {
        let identifier = identifier.into();
        if identifier.is_empty() || !identifier.chars().all(is_identifier_char) {
            return Err(Error::InvalidBackend { value: identifier });
        }
        Ok(BackendKind(identifier))
    }

    /// The built-in native backend, which shells out to devkitPro tooling.
    pub fn native() -> Self {
        BackendKind("native".to_owned())
    }

    /// The built-in pure-Rust backend.
    pub fn rust() -> Self {
        BackendKind("rust".to_owned())
    }

    /// The backend identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for BackendKind {
    fn default() -> Self {
        BackendKind::native()
    }
}

impl fmt::Display for BackendKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for BackendKind {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        BackendKind::new(value)
    }
}

impl TryFrom<String> for BackendKind {
    type Error = Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        BackendKind::new(value)
    }
}

impl From<BackendKind> for String {
    fn from(backend: BackendKind) -> Self {
        backend.0
    }
}

/// Whether a character is allowed in a backend identifier.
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
    fn parse_and_display_round_trip() {
        for backend in [BackendKind::native(), BackendKind::rust()] {
            assert_eq!(backend.to_string().parse::<BackendKind>().unwrap(), backend);
        }
    }

    #[test]
    fn defaults_to_native() {
        assert_eq!(BackendKind::default(), BackendKind::native());
    }

    #[test]
    fn accepts_an_arbitrary_plugin_identifier() {
        assert_eq!(BackendKind::new("dkpm").unwrap().as_str(), "dkpm");
    }

    #[test]
    fn rejects_invalid_identifiers() {
        for invalid in ["", "Native", "no spaces"] {
            assert!(matches!(
                BackendKind::new(invalid),
                Err(Error::InvalidBackend { .. }),
            ));
        }
    }

    #[test]
    fn serde_round_trips_as_a_string() {
        let backend = BackendKind::rust();
        let json = serde_json::to_string(&backend).unwrap();
        assert_eq!(json, "\"rust\"");
        assert_eq!(serde_json::from_str::<BackendKind>(&json).unwrap(), backend);
    }
}

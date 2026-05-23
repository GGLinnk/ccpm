//! Source languages a ccpm package can be written in.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// The language a ccpm package's sources are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Language {
    /// C++.
    Cpp,
    /// C.
    C,
    /// Rust.
    Rust,
    /// A mix of C/C++ and Rust within one package.
    Mixed,
}

impl Language {
    /// The lowercase identifier used in manifests.
    pub fn as_str(self) -> &'static str {
        match self {
            Language::Cpp => "cpp",
            Language::C => "c",
            Language::Rust => "rust",
            Language::Mixed => "mixed",
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Language {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "cpp" => Ok(Language::Cpp),
            "c" => Ok(Language::C),
            "rust" => Ok(Language::Rust),
            "mixed" => Ok(Language::Mixed),
            _ => Err(Error::UnknownLanguage {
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
        for language in [Language::Cpp, Language::C, Language::Rust, Language::Mixed] {
            assert_eq!(language.to_string().parse::<Language>().unwrap(), language);
        }
    }

    #[test]
    fn rejects_unknown_language() {
        let err = "haskell".parse::<Language>().unwrap_err();
        assert!(matches!(err, Error::UnknownLanguage { value } if value == "haskell"));
    }

    #[test]
    fn serde_roundtrip_all_variants() {
        for (language, repr) in [
            (Language::Cpp, "\"cpp\""),
            (Language::C, "\"c\""),
            (Language::Rust, "\"rust\""),
            (Language::Mixed, "\"mixed\""),
        ] {
            assert_eq!(serde_json::to_string(&language).unwrap(), repr);
            assert_eq!(serde_json::from_str::<Language>(repr).unwrap(), language);
        }
    }
}

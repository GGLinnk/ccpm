//! The `[package.nacp]` table.

use ccpm_core::Version;
use serde::{Deserialize, Serialize};

/// Switch application metadata written into the NACP blob.
///
/// Every field is optional. An unset field falls back to the corresponding
/// `[package]` field when the NACP is resolved by the packaging layer:
/// `title` to the package name, `author` to the first package author, and
/// `version` to the package version. An absent `[package.nacp]` table is
/// therefore equivalent to one that defers every field to the package.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nacp {
    /// Application title; defaults to the package name when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Application author; defaults to the first package author when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Application version; defaults to the package version when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_table_defers_every_field() {
        let nacp: Nacp = toml::from_str("").unwrap();
        assert_eq!(nacp, Nacp::default());
        assert!(nacp.title.is_none());
        assert!(nacp.author.is_none());
        assert!(nacp.version.is_none());
    }

    #[test]
    fn a_partial_table_keeps_unset_fields_deferred() {
        let nacp: Nacp = toml::from_str(r#"title = "NX Diag""#).unwrap();
        assert_eq!(nacp.title.as_deref(), Some("NX Diag"));
        assert!(nacp.author.is_none());
        assert!(nacp.version.is_none());
    }

    #[test]
    fn a_full_table_round_trips() {
        let text = "title = \"NX Diag\"\nauthor = \"GGLinnk\"\nversion = \"1.0.0\"\n";
        let nacp: Nacp = toml::from_str(text).unwrap();
        assert_eq!(nacp.title.as_deref(), Some("NX Diag"));
        assert_eq!(nacp.author.as_deref(), Some("GGLinnk"));
        assert_eq!(nacp.version.unwrap().to_string(), "1.0.0");
    }
}

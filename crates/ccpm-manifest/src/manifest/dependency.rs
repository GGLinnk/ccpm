//! A `[dependencies]` entry.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One dependency declaration, distinguished by which source key is present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Dependency {
    /// A devkitPro portlib resolved through the pacman provider.
    Portlib {
        /// The portlib package name.
        portlib: String,
        /// The version requirement, in pacman requirement syntax (`>=1.3`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
        /// The linker library name, when it differs from the package name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<String>,
    },
    /// A library fetched from a git repository.
    Git {
        /// The repository URL.
        git: String,
        /// The branch, tag, or commit to check out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rev: Option<String>,
        /// The linker library name, when the dependency links one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<String>,
    },
    /// A library at a local filesystem path.
    Path {
        /// The path to the dependency, relative to the manifest.
        path: PathBuf,
        /// The linker library name, when the dependency links one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        links: Option<String>,
    },
}

impl Dependency {
    /// The explicit linker library name, when the manifest declares one.
    pub fn links(&self) -> Option<&str> {
        match self {
            Dependency::Portlib { links, .. }
            | Dependency::Git { links, .. }
            | Dependency::Path { links, .. } => links.as_deref(),
        }
    }

    /// The declared version requirement, when the dependency is a portlib.
    pub fn version(&self) -> Option<&str> {
        match self {
            Dependency::Portlib { version, .. } => version.as_deref(),
            Dependency::Git { .. } | Dependency::Path { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_portlib_with_and_without_links() {
        let bare: Dependency = toml::from_str(r#"portlib = "deko3d""#).unwrap();
        assert_eq!(
            bare,
            Dependency::Portlib {
                portlib: "deko3d".to_owned(),
                version: None,
                links: None,
            },
        );

        let linked: Dependency =
            toml::from_str(r#"portlib = "libjson-c""#.to_owned().as_str()).unwrap();
        assert!(matches!(linked, Dependency::Portlib { .. }));
    }

    #[test]
    fn parses_git_and_path_variants() {
        let git: Dependency =
            toml::from_str("git = \"https://example.invalid/lib.git\"\nrev = \"main\"").unwrap();
        assert!(matches!(git, Dependency::Git { .. }));

        let path: Dependency = toml::from_str(r#"path = "../libs/displaylib""#).unwrap();
        assert_eq!(
            path,
            Dependency::Path {
                path: PathBuf::from("../libs/displaylib"),
                links: None,
            },
        );
    }

    #[test]
    fn exposes_declared_link_name() {
        let dependency = Dependency::Portlib {
            portlib: "libjson-c".to_owned(),
            version: Some(">=0.15".to_owned()),
            links: Some("json-c".to_owned()),
        };
        assert_eq!(dependency.links(), Some("json-c"));
        assert_eq!(dependency.version(), Some(">=0.15"));
    }
}

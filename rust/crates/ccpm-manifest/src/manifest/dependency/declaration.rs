//! A `[dependencies]` entry.

use serde::{Deserialize, Serialize};

use crate::manifest::{GitDependency, PathDependency, RegistryDependency};

/// One dependency declaration.
///
/// The table key is the full real package name, used verbatim by the resolver;
/// the value selects the source. A bare version string or a table carrying
/// neither `git` nor `path` is a provider/registry package; a `git` key is a
/// git source; a `path` key is a local path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Dependency {
    /// Version-requirement shorthand: `switch-glm = "0.9.9"`.
    Version(String),
    /// A library fetched from a git repository.
    Git(GitDependency),
    /// A library at a local filesystem path.
    Path(PathDependency),
    /// A package resolved through a provider/registry by its full name.
    Registry(RegistryDependency),
}

impl Dependency {
    /// Whether this dependency resolves through a provider/registry.
    pub fn is_registry(&self) -> bool {
        matches!(self, Dependency::Version(_) | Dependency::Registry(_))
    }

    /// The explicit linker library name, when the manifest declares one.
    pub fn links(&self) -> Option<&str> {
        match self {
            Dependency::Version(_) => None,
            Dependency::Registry(registry) => registry.links.as_deref(),
            Dependency::Git(git) => git.links.as_deref(),
            Dependency::Path(path) => path.links.as_deref(),
        }
    }

    /// The declared version requirement, when the dependency is a registry
    /// package.
    pub fn version(&self) -> Option<&str> {
        match self {
            Dependency::Version(requirement) => Some(requirement),
            Dependency::Registry(registry) => registry.version.as_deref(),
            Dependency::Git(_) | Dependency::Path(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn parses_the_version_shorthand() {
        let dependency: Dependency = toml::Value::from(">=1.3").try_into().unwrap();
        assert_eq!(dependency, Dependency::Version(">=1.3".to_owned()));
        assert_eq!(dependency.version(), Some(">=1.3"));
        assert!(dependency.is_registry());
    }

    #[test]
    fn parses_a_registry_table_with_links() {
        let dependency: Dependency = toml::from_str(
            r#"version = ">=0.15"
links = "json-c""#,
        )
        .unwrap();
        assert_eq!(
            dependency,
            Dependency::Registry(RegistryDependency {
                version: Some(">=0.15".to_owned()),
                links: Some("json-c".to_owned()),
            }),
        );
        assert_eq!(dependency.links(), Some("json-c"));
        assert_eq!(dependency.version(), Some(">=0.15"));
    }

    #[test]
    fn parses_an_unconstrained_registry_table() {
        let dependency: Dependency = toml::from_str("").unwrap();
        assert_eq!(
            dependency,
            Dependency::Registry(RegistryDependency::default())
        );
        assert!(dependency.is_registry());
        assert_eq!(dependency.version(), None);
    }

    #[test]
    fn parses_the_git_variant() {
        let git: Dependency =
            toml::from_str("git = \"https://example.invalid/lib.git\"\nrev = \"main\"").unwrap();
        assert_eq!(
            git,
            Dependency::Git(GitDependency {
                git: "https://example.invalid/lib.git".to_owned(),
                rev: Some("main".to_owned()),
                links: None,
            }),
        );
        assert!(!git.is_registry());
    }

    #[test]
    fn parses_the_path_variant() {
        let path: Dependency = toml::from_str(r#"path = "../libs/displaylib""#).unwrap();
        assert_eq!(
            path,
            Dependency::Path(PathDependency {
                path: PathBuf::from("../libs/displaylib"),
                links: None,
            }),
        );
    }
}

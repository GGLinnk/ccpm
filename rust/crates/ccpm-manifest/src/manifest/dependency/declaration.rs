//! A `[dependencies]` entry.

use serde::{Deserialize, Serialize};

use crate::manifest::{GitDependency, PathDependency, RegistryDependency};

/// One dependency declaration.
///
/// The table key is the full real package name, used verbatim by the resolver;
/// the value selects the source. A bare version string or a table carrying
/// neither `git` nor `path` is a provider/registry package; a `git` key is a
/// git source; a `path` key is a local path.
/// Every table form takes `optional`, `features` and `default-features`.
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

    /// Whether the dependency is left out until a feature activates it.
    pub fn is_optional(&self) -> bool {
        match self {
            Dependency::Version(_) => false,
            Dependency::Registry(registry) => registry.optional,
            Dependency::Git(git) => git.optional,
            Dependency::Path(path) => path.optional,
        }
    }

    /// The features the entry asks of the package.
    pub fn features(&self) -> &[String] {
        match self {
            Dependency::Version(_) => &[],
            Dependency::Registry(registry) => &registry.features,
            Dependency::Git(git) => &git.features,
            Dependency::Path(path) => &path.features,
        }
    }

    /// Whether the entry asks for the `default` feature of the package.
    pub fn uses_default_features(&self) -> bool {
        match self {
            Dependency::Version(_) => true,
            Dependency::Registry(registry) => registry.default_features,
            Dependency::Git(git) => git.default_features,
            Dependency::Path(path) => path.default_features,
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
                ..RegistryDependency::default()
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
                rev: Some("main".to_owned()),
                ..GitDependency::new("https://example.invalid/lib.git")
            }),
        );
        assert!(!git.is_registry());
    }

    #[test]
    fn parses_the_path_variant() {
        let path: Dependency = toml::from_str(r#"path = "../libs/displaylib""#).unwrap();
        assert_eq!(
            path,
            Dependency::Path(PathDependency::new(PathBuf::from("../libs/displaylib"))),
        );
    }

    #[test]
    fn a_dependency_is_always_built_with_its_default_features_unless_it_says_otherwise() {
        for written in ["\"1.0\"", "{}", "{ path = \"a\" }", "{ git = \"b\" }"] {
            let dependency = entry(written);

            assert!(!dependency.is_optional(), "{written}");
            assert!(dependency.uses_default_features(), "{written}");
            assert!(dependency.features().is_empty(), "{written}");
        }
    }

    #[test]
    fn every_table_form_takes_the_keys_of_features() {
        let keys = "optional = true, features = [\"tls\"], default-features = false";
        for source in ["version = \"1\"", "path = \"a\"", "git = \"b\""] {
            let dependency = entry(&format!("{{ {source}, {keys} }}"));

            assert!(dependency.is_optional(), "{source}");
            assert!(!dependency.uses_default_features(), "{source}");
            assert_eq!(dependency.features(), ["tls"], "{source}");
        }
    }

    /// The dependency an entry written `value` declares.
    fn entry(value: &str) -> Dependency {
        let mut table: toml::Table = toml::from_str(&format!("entry = {value}")).unwrap();
        table.remove("entry").unwrap().try_into().unwrap()
    }
}

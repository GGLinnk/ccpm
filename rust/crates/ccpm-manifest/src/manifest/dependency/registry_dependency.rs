//! A dependency on a provider or registry package.

use serde::{Deserialize, Serialize};

use crate::manifest::dependency::default_features::{enabled, is_enabled};

/// The detailed form of a provider/registry package dependency.
///
/// The package name is the dependency's table key; this table only carries
/// the source-specific extras.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RegistryDependency {
    /// The version requirement, in the source's requirement syntax (`>=1.3`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The linker library name, when it differs from the package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<String>,
    /// Whether the dependency is left out until a feature activates it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// The features asked of the package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    /// Whether the `default` feature of the package is asked of it.
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub default_features: bool,
}

impl Default for RegistryDependency {
    /// Any version of a package that is always built, with its default features.
    fn default() -> Self {
        RegistryDependency {
            version: None,
            links: None,
            optional: false,
            features: Vec::new(),
            default_features: enabled(),
        }
    }
}

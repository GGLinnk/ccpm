//! A dependency on a provider or registry package.

use serde::{Deserialize, Serialize};

/// The detailed form of a provider/registry package dependency.
///
/// The package name is the dependency's table key; this table only carries
/// the source-specific extras.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RegistryDependency {
    /// The version requirement, in the source's requirement syntax (`>=1.3`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The linker library name, when it differs from the package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<String>,
}

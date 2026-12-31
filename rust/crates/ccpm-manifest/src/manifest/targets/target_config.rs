//! The detailed form of a target.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::manifest::{BackendSelector, Dependency};

/// The detailed form of a target spec.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TargetConfig {
    /// Backends that can build this target, in preference order.
    pub backends: Vec<BackendSelector>,
    /// Whether this target is built when none is named on the command line.
    #[serde(default)]
    pub default: bool,
    /// Whether this target may be built at all.
    #[serde(default = "enabled_default")]
    pub enabled: bool,
    /// Dependencies that add to or override the global `[dependencies]` table
    /// when building this target.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dependencies: BTreeMap<String, Dependency>,
}

/// A target is enabled unless the manifest explicitly disables it.
fn enabled_default() -> bool {
    true
}

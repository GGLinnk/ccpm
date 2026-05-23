//! The `[package.targets]` table.

use std::collections::BTreeMap;

use ccpm_core::Target;
use serde::{Deserialize, Serialize};

/// The set of targets a package builds for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Targets {
    /// The target built when none is named on the command line; unset means
    /// the build layer chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Target>,
    /// Per-target configuration, keyed by the target identifier.
    #[serde(flatten)]
    pub configs: BTreeMap<Target, TargetConfig>,
}

/// Configuration for one target within `[package.targets]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetConfig {
    /// Whether the package may be built for this target.
    #[serde(default = "enabled_default")]
    pub enabled: bool,
}

impl Default for TargetConfig {
    fn default() -> Self {
        TargetConfig {
            enabled: enabled_default(),
        }
    }
}

/// A target is enabled unless the manifest explicitly disables it.
fn enabled_default() -> bool {
    true
}

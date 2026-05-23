//! A `[profile.*]` table.

use serde::{Deserialize, Serialize};

/// Optimization and debug settings for one named build profile.
///
/// Every field is optional; an unset field falls back to the profile
/// default resolved by the build layer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ProfileConfig {
    /// Optimization level passed as `-O<value>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opt_level: Option<u8>,
    /// Whether debug information is emitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debug: Option<bool>,
    /// Whether the linked artifact is stripped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<bool>,
    /// Whether link-time optimization (`-flto`) is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lto: Option<bool>,
}

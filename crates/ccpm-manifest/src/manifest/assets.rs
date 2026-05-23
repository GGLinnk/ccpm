//! The `[package.assets]` table.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Asset inputs bundled into the final artifact.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assets {
    /// Icon path; defaults to the libnx default icon when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<PathBuf>,
    /// romfs directory embedded into the artifact; omitted when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub romfs: Option<PathBuf>,
}

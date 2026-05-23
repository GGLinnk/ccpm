//! The `[backend]` table.

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

/// Backend selection declared by a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackendConfig {
    /// The backend used when none is forced by a flag or environment override.
    pub default: BackendKind,
}

//! The detailed form of a backend choice.

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

/// The detailed form of a backend selector, open to per-backend options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct BackendOptions {
    /// The backend plugin name.
    pub name: BackendKind,
}

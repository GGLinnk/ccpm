//! The choice of a backend within a target.

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

use crate::manifest::BackendOptions;

/// A backend choice within a target: a bare name, or a table of options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BackendSelector {
    /// Shorthand: `"gcc"`.
    Name(BackendKind),
    /// Detailed: `{ name = "gcc", ... }`.
    Detailed(BackendOptions),
}

impl BackendSelector {
    /// The backend plugin name.
    pub fn name(&self) -> &BackendKind {
        match self {
            BackendSelector::Name(name) => name,
            BackendSelector::Detailed(options) => &options.name,
        }
    }
}

//! The spec of one target.

use std::collections::BTreeMap;

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

use crate::manifest::{BackendSelector, Dependency, TargetConfig};

/// One target's spec: a bare backend list, or a table with more settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TargetSpec {
    /// Shorthand: `switch = ["dkpm"]`.
    Backends(Vec<BackendSelector>),
    /// Detailed: `[targets.linux] backends = [...]`, `default = true`.
    Detailed(TargetConfig),
}

impl TargetSpec {
    /// The backends that can build this target, in preference order.
    pub fn backends(&self) -> &[BackendSelector] {
        match self {
            TargetSpec::Backends(backends) => backends,
            TargetSpec::Detailed(config) => &config.backends,
        }
    }

    /// Whether this target is the default build target.
    pub fn is_default(&self) -> bool {
        matches!(self, TargetSpec::Detailed(config) if config.default)
    }

    /// Whether this target may be built.
    pub fn is_enabled(&self) -> bool {
        match self {
            TargetSpec::Backends(_) => true,
            TargetSpec::Detailed(config) => config.enabled,
        }
    }

    /// The target's dependency overlay, when declared in the detailed form.
    ///
    /// The shorthand backend-list form carries no overlay.
    pub fn dependencies(&self) -> Option<&BTreeMap<String, Dependency>> {
        match self {
            TargetSpec::Backends(_) => None,
            TargetSpec::Detailed(config) => Some(&config.dependencies),
        }
    }

    /// The preferred backend: the one named by `override_name` if it is among
    /// the candidates, otherwise the first candidate.
    pub fn select_backend(&self, override_name: Option<&BackendKind>) -> Option<&BackendKind> {
        let candidates = self.backends();
        if let Some(name) = override_name {
            return candidates
                .iter()
                .map(BackendSelector::name)
                .find(|candidate| *candidate == name);
        }
        candidates.first().map(BackendSelector::name)
    }
}

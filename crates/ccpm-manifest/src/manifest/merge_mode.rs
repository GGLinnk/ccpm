//! Library merge strategy.

use serde::{Deserialize, Serialize};

/// How a library dependency is combined into its consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MergeMode {
    /// Compile the library into its own static archive and link it, the way
    /// cargo builds a dependency crate.
    #[default]
    Static,
    /// Compile the library's sources directly into the consumer, inlining it
    /// rather than linking a separate archive.
    Source,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;

    #[test]
    fn a_library_without_a_merge_setting_is_static() {
        let manifest = Manifest::from_toml_str("[lib]\nsources = [\"source\"]\n").unwrap();
        assert_eq!(manifest.lib.unwrap().merge, MergeMode::Static);
    }
}

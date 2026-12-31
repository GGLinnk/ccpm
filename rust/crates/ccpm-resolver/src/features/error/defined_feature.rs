//! A feature as the define it gives names it.

use std::fmt;
use std::path::PathBuf;

/// One feature of one package of a graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinedFeature {
    /// The package.
    pub package: String,
    /// The feature of it.
    pub feature: String,
    /// The manifest of the package.
    pub manifest: PathBuf,
}

impl fmt::Display for DefinedFeature {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let DefinedFeature {
            package,
            feature,
            manifest,
        } = self;
        write!(
            formatter,
            "`{feature}` of {package} ({})",
            manifest.display()
        )
    }
}

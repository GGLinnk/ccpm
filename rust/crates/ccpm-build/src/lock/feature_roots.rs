//! The packages features are asked of.

use ccpm_resolver::FeatureRoot;
use ccpm_workspace::LoadedPackage;

/// Each package as a root of a feature activation.
pub fn feature_roots<'a>(packages: &[&'a LoadedPackage]) -> Vec<FeatureRoot<'a>> {
    packages
        .iter()
        .map(|package| FeatureRoot {
            directory: package.root(),
            manifest: package.manifest(),
        })
        .collect()
}

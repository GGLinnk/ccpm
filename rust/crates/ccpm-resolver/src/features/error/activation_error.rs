//! Why the features asked for cannot be activated.

use std::path::PathBuf;

use crate::features::error::{DefinedFeature, Requester};

/// A request for features that the packages cannot meet.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ActivationError {
    /// The command line names a dependency with `dep:`.
    #[error("`{value}` names a dependency with `dep:`, which only a manifest may write")]
    DependencyRequested {
        /// The value asked for.
        value: String,
    },

    /// The command line asks for something that is neither a feature nor `package/feature`.
    #[error("`{value}` is no feature: write `feature` or `package/feature`")]
    MalformedRequest {
        /// The value asked for.
        value: String,
    },

    /// No selected package has what the command line asks for.
    #[error(
        "no selected package has the features asked for: {}; selected: {}",
        .features.join(", "),
        listed(.manifests)
    )]
    UnknownFeatures {
        /// The values no package has, in order.
        features: Vec<String>,
        /// The manifests of the selected packages.
        manifests: Vec<PathBuf>,
    },

    /// A feature is asked of a package that does not declare it.
    #[error(
        "{requester} asks for the feature `{feature}` of {package}, which {} does not declare",
        .manifest.display()
    )]
    FeatureNotDeclared {
        /// What asks.
        requester: Requester,
        /// The package asked.
        package: String,
        /// The feature asked for.
        feature: String,
        /// The manifest of the package asked.
        manifest: PathBuf,
    },

    /// Features of two packages give one preprocessor define.
    #[error(
        "the features {first} and {second} would both be the define {define}, \
         so no source could tell them apart; rename a package or a feature"
    )]
    SharedDefine {
        /// The define both give.
        define: String,
        /// The feature of the package whose name comes first.
        first: Box<DefinedFeature>,
        /// The other one.
        second: Box<DefinedFeature>,
    },

    /// A feature is asked of a registry package.
    #[error(
        "{requester} asks for the feature `{feature}` of the registry package {package}, \
         and registry packages declare no features"
    )]
    RegistryFeature {
        /// What asks.
        requester: Requester,
        /// The registry package.
        package: String,
        /// The feature asked for.
        feature: String,
    },
}

/// The paths of manifests in the words of one sentence.
fn listed(manifests: &[PathBuf]) -> String {
    let manifests: Vec<String> = manifests
        .iter()
        .map(|manifest| manifest.display().to_string())
        .collect();
    manifests.join(", ")
}

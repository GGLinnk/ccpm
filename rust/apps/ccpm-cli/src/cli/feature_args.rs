//! The arguments that choose the features of the packages a command operates on.

use ccpm_resolver::{ActivationError, FeatureRequest};

/// Which features a command activates.
#[derive(clap::Args)]
pub struct FeatureArgs {
    /// Features to activate, separated by commas or spaces; repeat the option to add more.
    ///
    /// `package/feature` names the feature of a member or of a dependency.
    #[arg(short = 'F', long, env = "CCPM_FEATURES", value_delimiter = ',')]
    pub features: Vec<String>,
    /// Activate every feature of the selected packages.
    #[arg(long, env = "CCPM_ALL_FEATURES")]
    pub all_features: bool,
    /// Leave the `default` feature of the selected packages off.
    #[arg(long, env = "CCPM_NO_DEFAULT_FEATURES")]
    pub no_default_features: bool,
}

impl FeatureArgs {
    /// The request these arguments make.
    ///
    /// # Errors
    ///
    /// The failures of [`FeatureRequest::new`].
    pub fn request(&self) -> Result<FeatureRequest, ActivationError> {
        FeatureRequest::new(&self.features, self.all_features, !self.no_default_features)
    }
}

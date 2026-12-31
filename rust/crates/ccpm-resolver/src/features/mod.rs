//! Which features and optional dependencies a graph activates, in the model of cargo.

mod activation;
mod active_features;
mod error;
mod feature_request;
mod feature_root;
mod graph_features;

pub use activation::{activate, check_request};
pub use active_features::ActiveFeatures;
pub use error::{ActivationError, DefinedFeature, Requester};
pub use feature_request::FeatureRequest;
pub use feature_root::FeatureRoot;
pub use graph_features::GraphFeatures;

//! Dependency graph resolution into the ccpm.lock lockfile.

mod error;
mod features;
mod resolve;

pub use error::{Error, LockedPackageUnavailable, Result, StatedRequirement};
pub use features::{
    ActivationError, ActiveFeatures, DefinedFeature, FeatureRequest, FeatureRoot, GraphFeatures,
    Requester, activate, check_request,
};
pub use resolve::{pinned, resolve, resolve_from_lock};

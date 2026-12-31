//! The artifact-packaging capability and its inputs.

mod app_metadata;
mod package_request;
mod packaging_backend;

pub use app_metadata::AppMetadata;
pub use package_request::PackageRequest;
pub use packaging_backend::PackagingBackend;

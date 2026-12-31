//! The package-management capability and its data.

mod package_backend;
mod package_meta;
mod pinned_package;

pub use package_backend::PackageBackend;
pub use package_meta::PackageMeta;
pub use pinned_package::PinnedPackage;

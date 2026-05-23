//! Backend capability traits, one per build-pipeline concern.

mod build;
mod debug;
mod package;
mod packaging;

pub use build::{BuildBackend, CompileLanguage, CompileUnit, LinkSpec};
pub use debug::DebugBackend;
pub use package::{PackageBackend, PackageMeta};
pub use packaging::{AppMetadata, PackageRequest, PackagingBackend};

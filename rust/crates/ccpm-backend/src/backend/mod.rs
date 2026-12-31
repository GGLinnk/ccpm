//! Backend capability traits, one per build-pipeline concern.

mod build;
mod debug;
mod output;
mod package;
mod packaging;

pub use build::{BuildBackend, CompileLanguage, CompileUnit, LinkSpec};
pub use debug::DebugBackend;
pub use output::{BuiltFile, Diagnostic};
pub use package::{PackageBackend, PackageMeta, PinnedPackage};
pub use packaging::{AppMetadata, PackageRequest, PackagingBackend};

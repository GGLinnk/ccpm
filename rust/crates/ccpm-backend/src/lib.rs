//! Backend capability trait definitions.
//!
//! This crate declares the four capability traits and their data types but
//! contains no implementations. The native and Rust backends each implement
//! these traits in their own crate, keeping the backend split a compile-time
//! boundary.

mod backend;
mod backend_set;
mod error;

pub use backend::{
    AppMetadata, BuildBackend, BuiltFile, CompileLanguage, CompileUnit, DebugBackend, Diagnostic,
    LinkSpec, PackageBackend, PackageMeta, PackageRequest, PackagingBackend, PinnedPackage,
};
pub use backend_set::BackendSet;
pub use error::{Error, Result};

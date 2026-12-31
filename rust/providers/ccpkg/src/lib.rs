//! Client for the ccpkg registry.
//!
//! ccpkg is ccpm's package registry: crates.io for C/C++. This crate reads
//! its sparse package index, resolves package versions, and publishes new
//! ones.

mod archive;
mod client;
mod constants;
mod error;
mod index;
mod package_name;
mod publish;
mod registry;
mod resolve;

pub use client::CcpkgClient;
pub use error::{Error, Result};
pub use index::{IndexDependency, IndexRecord, index_path, parse_index_file};
pub use package_name::{MAX_REGISTRY_NAME_BYTES, PackageNameError, check_package_name};
pub use publish::PublishRequest;
pub use registry::CcpkgRegistry;
pub use resolve::{RecordSet, solve};

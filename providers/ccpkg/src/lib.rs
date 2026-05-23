//! Client for the ccpkg registry.
//!
//! ccpkg is ccpm's package registry: crates.io for C/C++. This crate reads
//! its sparse package index, resolves package versions, and publishes new
//! ones.

mod archive;
mod client;
mod error;
mod http;
mod index;
mod publish;
mod registry;
mod resolve;

pub use client::CcpkgClient;
pub use error::{Error, Result};
pub use index::{IndexDependency, IndexRecord, index_path, parse_index_file};
pub use publish::PublishRequest;
pub use registry::CcpkgRegistry;
pub use resolve::{RecordSet, solve};

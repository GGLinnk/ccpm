//! The publish envelope exchanged with a ccpkg registry.

use serde::{Deserialize, Serialize};

use crate::index::IndexDependency;

/// The envelope `ccpm publish` sends to a registry's publish endpoint.
///
/// Shared between the client that builds it and the server that validates it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishRequest {
    /// The package name.
    pub name: String,
    /// The semantic version being published.
    pub vers: String,
    /// The dependencies of this version.
    #[serde(default)]
    pub deps: Vec<IndexDependency>,
    /// The linker library name, when it differs from the package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<String>,
    /// The package archive, base64-encoded.
    pub archive_base64: String,
}

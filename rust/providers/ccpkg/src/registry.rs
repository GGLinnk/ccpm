//! A ccpkg registry, addressed by its root URL.

use crate::error::{Error, Result};
use crate::index::index_path;

/// A ccpkg registry, addressed by the root URL of its HTTP service.
///
/// The sparse index is served under `<root>/index/` and the publish endpoint
/// at `<root>/api/v1/publish`.
#[derive(Debug, Clone)]
pub struct CcpkgRegistry {
    root: String,
}

impl CcpkgRegistry {
    /// Build a registry from the root URL of its service.
    ///
    /// The URL must be HTTPS.
    pub fn new(root: impl Into<String>) -> Result<Self> {
        let root = root.into();
        if !root.starts_with("https://") {
            return Err(Error::RegistryNotHttps { url: root });
        }
        Ok(CcpkgRegistry {
            root: root.trim_end_matches('/').to_owned(),
        })
    }

    /// The root URL of the service, without a trailing slash.
    pub fn root(&self) -> &str {
        &self.root
    }

    /// The URL of a package's index file.
    pub fn index_url(&self, name: &str) -> String {
        format!("{}/index/{}", self.root, index_path(name))
    }

    /// The URL of a package version's archive.
    pub fn archive_url(&self, name: &str, version: &str) -> String {
        format!("{}/archives/{name}/{name}-{version}.tar.zst", self.root)
    }

    /// The URL of the publish endpoint.
    pub fn publish_url(&self) -> String {
        format!("{}/api/v1/publish", self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_index_and_publish_urls() {
        let registry = CcpkgRegistry::new("https://registry.ccpkg.org/").unwrap();
        assert_eq!(
            registry.index_url("switch-glm"),
            "https://registry.ccpkg.org/index/sw/it/switch-glm",
        );
        assert_eq!(
            registry.publish_url(),
            "https://registry.ccpkg.org/api/v1/publish",
        );
        assert_eq!(
            registry.archive_url("switch-glm", "1.0.0"),
            "https://registry.ccpkg.org/archives/switch-glm/switch-glm-1.0.0.tar.zst",
        );
    }

    #[test]
    fn rejects_a_non_https_registry() {
        assert!(matches!(
            CcpkgRegistry::new("http://registry.ccpkg.org"),
            Err(Error::RegistryNotHttps { .. }),
        ));
    }
}

//! A pacman repository: an HTTPS base URL and a repository name.

use crate::error::{Error, Result};

/// A pacman repository, identified by a base URL and a repository name.
///
/// The sync database lives at `<base>/<name>.db` and package archives at
/// `<base>/<filename>`, matching the layout every pacman mirror serves.
#[derive(Debug, Clone)]
pub struct Repository {
    base_url: String,
    name: String,
}

impl Repository {
    /// Build a repository from a base URL and a repository name.
    ///
    /// The base URL must be HTTPS and the name must be non-empty.
    pub fn new(base_url: impl Into<String>, name: impl Into<String>) -> Result<Self> {
        let base_url = base_url.into();
        let name = name.into();
        if !base_url.starts_with("https://") {
            return Err(Error::RepositoryNotHttps { url: base_url });
        }
        if name.is_empty() {
            return Err(Error::RepositoryNameEmpty);
        }
        Ok(Repository {
            base_url: base_url.trim_end_matches('/').to_owned(),
            name,
        })
    }

    /// The repository name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The URL of the repository's sync database.
    pub fn db_url(&self) -> String {
        format!("{}/{}.db", self.base_url, self.name)
    }

    /// The URL of a package archive served by this repository.
    pub fn package_url(&self, filename: &str) -> String {
        format!("{}/{}", self.base_url, filename)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_db_and_package_urls() {
        let repo = Repository::new("https://pkg.devkitpro.org/packages/", "dkp-libnx").unwrap();
        assert_eq!(
            repo.db_url(),
            "https://pkg.devkitpro.org/packages/dkp-libnx.db"
        );
        assert_eq!(
            repo.package_url("switch-glm-1.0.1-1-any.pkg.tar.zst"),
            "https://pkg.devkitpro.org/packages/switch-glm-1.0.1-1-any.pkg.tar.zst",
        );
    }

    #[test]
    fn rejects_a_non_https_base_url() {
        assert!(matches!(
            Repository::new("http://pkg.devkitpro.org", "dkp-libnx"),
            Err(Error::RepositoryNotHttps { .. }),
        ));
    }

    #[test]
    fn rejects_an_empty_name() {
        assert!(matches!(
            Repository::new("https://pkg.devkitpro.org", ""),
            Err(Error::RepositoryNameEmpty),
        ));
    }
}

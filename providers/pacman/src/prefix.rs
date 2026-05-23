//! The install prefix: the directory packages are extracted into.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The directory a [`PacmanClient`](crate::PacmanClient) installs packages into.
///
/// The install ledger lives at `<root>/.ccpm-pacman/installed.json`, the
/// analogue of pacman's `var/lib/pacman` kept under the same root.
#[derive(Debug, Clone)]
pub struct InstallPrefix {
    root: PathBuf,
}

impl InstallPrefix {
    /// Open a prefix rooted at `root`, creating the directory if absent.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root).map_err(|source| Error::Io {
            operation: "creating the install prefix",
            path: root.clone(),
            source,
        })?;
        Ok(InstallPrefix { root })
    }

    /// The prefix root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path of the install ledger inside the prefix.
    pub fn ledger_path(&self) -> PathBuf {
        self.root.join(".ccpm-pacman").join("installed.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_the_root_and_locates_the_ledger() {
        let temp = tempfile::TempDir::new().unwrap();
        let root = temp.path().join("toolchain");
        let prefix = InstallPrefix::new(&root).unwrap();
        assert!(root.is_dir());
        assert_eq!(
            prefix.ledger_path(),
            root.join(".ccpm-pacman").join("installed.json"),
        );
    }
}

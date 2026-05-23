//! The prefix-local record of installed packages.

use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::install::record::InstalledPackage;
use crate::prefix::InstallPrefix;

/// The installed-package database kept inside an install prefix.
///
/// Backed by `<prefix>/.ccpm-pacman/installed.json`, this makes installs
/// idempotent: a package already recorded at the requested version is skipped.
#[derive(Debug, Clone)]
pub struct InstallLedger {
    path: PathBuf,
    packages: BTreeMap<String, InstalledPackage>,
}

impl InstallLedger {
    /// Load the ledger of a prefix, treating an absent file as empty.
    pub fn load(prefix: &InstallPrefix) -> Result<Self> {
        let path = prefix.ledger_path();
        let packages = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| Error::Ledger {
                operation: "parsing",
                path: path.clone(),
                source: io::Error::other(error),
            })?,
            Err(error) if error.kind() == ErrorKind::NotFound => BTreeMap::new(),
            Err(source) => {
                return Err(Error::Ledger {
                    operation: "reading",
                    path,
                    source,
                });
            }
        };
        Ok(InstallLedger { path, packages })
    }

    /// Whether a package is recorded as installed.
    pub fn contains(&self, name: &str) -> bool {
        self.packages.contains_key(name)
    }

    /// The record of an installed package, if present.
    pub fn get(&self, name: &str) -> Option<&InstalledPackage> {
        self.packages.get(name)
    }

    /// Record a package as installed, replacing any earlier record.
    pub(crate) fn record(&mut self, package: InstalledPackage) {
        self.packages.insert(package.name.clone(), package);
    }

    /// Write the ledger back to the prefix.
    pub(crate) fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| Error::Ledger {
                operation: "creating the directory of",
                path: self.path.clone(),
                source,
            })?;
        }
        let json = serde_json::to_vec_pretty(&self.packages).map_err(|error| Error::Ledger {
            operation: "serializing",
            path: self.path.clone(),
            source: io::Error::other(error),
        })?;
        std::fs::write(&self.path, json).map_err(|source| Error::Ledger {
            operation: "writing",
            path: self.path.clone(),
            source,
        })
    }
}

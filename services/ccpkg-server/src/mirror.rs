//! Mirroring devkitPro packages into a ccpkg registry.
//!
//! devkitPro's pacman repository keeps only the current version of each
//! package. Running this mirror repeatedly accumulates every version into the
//! `ccpkg` index, since published versions are never removed once recorded.

use std::path::Path;

use ccpm_ccpkg::{IndexDependency, IndexRecord};
use ccpm_pacman::{InstallPrefix, PacmanClient, Repository};

use crate::error::{Error, Result};
use crate::ops::hex_sha256;
use crate::storage::{AddOutcome, Storage};

/// The base URL devkitPro serves its package repositories from.
const DEVKITPRO_BASE: &str = "https://pkg.devkitpro.org/packages";

/// The devkitPro repository mirrored into `ccpkg`: the shared library repo.
const DEVKITPRO_REPOSITORY: &str = "dkp-libs";

/// What a mirror run added and what it already had.
pub struct MirrorReport {
    /// Versions newly mirrored into the registry.
    pub mirrored: usize,
    /// Versions already present, left untouched.
    pub already_present: usize,
}

/// Mirror the devkitPro package repository into the registry storage.
pub fn mirror(storage: &Storage, scratch: &Path) -> Result<MirrorReport> {
    let repository = Repository::new(DEVKITPRO_BASE, DEVKITPRO_REPOSITORY)?;
    let prefix = InstallPrefix::new(scratch)?;
    let mut client = PacmanClient::new(vec![repository], prefix);
    client.refresh()?;

    let packages = client.search("");
    tracing::info!(packages = packages.len(), "mirroring devkitPro packages");
    let mut report = MirrorReport {
        mirrored: 0,
        already_present: 0,
    };
    for package in packages {
        // A cheap, lock-free pre-check skips re-downloading versions already
        // held; `add_version` re-checks atomically before committing.
        let records = storage.read_index(&package.name)?;
        if records.iter().any(|record| record.vers == package.version) {
            report.already_present += 1;
            continue;
        }
        let archive = client.download_archive(&package.file_name)?;
        let checksum = hex_sha256(&archive);
        if !checksum.eq_ignore_ascii_case(&package.sha256) {
            return Err(Error::ChecksumMismatch {
                package: package.name.clone(),
                version: package.version.clone(),
                expected: package.sha256.clone(),
                computed: checksum,
            });
        }
        let record = IndexRecord {
            name: package.name.clone(),
            vers: package.version.clone(),
            deps: package
                .depends
                .iter()
                .map(|name| IndexDependency {
                    name: name.clone(),
                    req: "*".to_owned(),
                })
                .collect(),
            cksum: package.sha256.clone(),
            links: None,
            yanked: false,
        };
        match storage.add_version(record, &archive)? {
            AddOutcome::Added => {
                tracing::debug!(
                    package = %package.name,
                    version = %package.version,
                    "mirrored version",
                );
                report.mirrored += 1;
            }
            AddOutcome::AlreadyPresent => report.already_present += 1,
        }
    }
    Ok(report)
}

//! Orchestrating download, verification, extraction, and recording.

use ccpm_http::{ARCHIVE_RESPONSE_LIMIT, ByteLimit, HttpClient};

use crate::error::{Error, Result};
use crate::install::extract::extract_package;
use crate::install::ledger::InstallLedger;
use crate::install::record::{InstallResult, InstalledPackage};
use crate::install::verify::verify_sha256;
use crate::prefix::InstallPrefix;
use crate::repository::Repository;
use crate::resolve::ResolutionPlan;

/// Install every package in `plan` into `prefix`, recording each in `ledger`.
///
/// A package already recorded at the resolved version and checksum is left
/// in place and reported as [`InstallResult::AlreadyCurrent`].
pub(crate) fn install(
    http: &HttpClient,
    repositories: &[Repository],
    plan: &ResolutionPlan,
    prefix: &InstallPrefix,
    ledger: &mut InstallLedger,
    decompressed_limit: ByteLimit,
) -> Result<Vec<InstallResult>> {
    let mut results = Vec::with_capacity(plan.len());
    for package in plan.packages() {
        if let Some(current) = ledger.get(&package.name)
            && current.version == package.version
            && current.sha256 == package.sha256
        {
            results.push(InstallResult::AlreadyCurrent(current.clone()));
            continue;
        }
        let archive = fetch_package(http, repositories, &package.file_name)?;
        verify_sha256(&archive, &package.sha256, &package.name)?;
        extract_package(&archive, prefix, &package.name, decompressed_limit)?;
        let record = InstalledPackage {
            name: package.name.clone(),
            version: package.version.clone(),
            sha256: package.sha256.clone(),
        };
        ledger.record(record.clone());
        ledger.save()?;
        results.push(InstallResult::Installed(record));
    }
    Ok(results)
}

/// Fetch a package archive, trying each repository until one serves it.
pub(crate) fn fetch_package(
    http: &HttpClient,
    repositories: &[Repository],
    file_name: &str,
) -> Result<Vec<u8>> {
    let mut last_error = None;
    for repository in repositories {
        match http.get(&repository.package_url(file_name), ARCHIVE_RESPONSE_LIMIT) {
            Ok(bytes) => return Ok(bytes),
            Err(error) => last_error = Some(Error::from(error)),
        }
    }
    Err(last_error.unwrap_or(Error::NoRepositoriesConfigured))
}

//! One mirror run against devkitPro.

use std::path::Path;

use ccpm_pacman::{InstallPrefix, PacmanClient, Repository};

use crate::error::Result;
use crate::mirror::constants::{DEVKITPRO_BASE, DEVKITPRO_REPOSITORY};
use crate::mirror::packages::mirror_packages;
use crate::mirror::report::MirrorReport;
use crate::mirror::settings::MirrorSettings;
use crate::storage::Storage;

/// Mirror the devkitPro package repository into the registry storage.
///
/// # Errors
///
/// A failure of the run as a whole, its repository database included.
/// A package that could not be mirrored is named in the report.
pub fn mirror(storage: &Storage, scratch: &Path, settings: MirrorSettings) -> Result<MirrorReport> {
    let repository = Repository::new(DEVKITPRO_BASE, DEVKITPRO_REPOSITORY)?;
    let prefix = InstallPrefix::new(scratch)?;
    let mut client = PacmanClient::new(vec![repository], prefix);
    client.set_decompressed_limit(settings.decompressed_limit);
    client.set_time_limits(settings.time_limits);
    client.refresh()?;

    let packages = client.search("");
    tracing::info!(packages = packages.len(), "mirroring devkitPro packages");
    Ok(mirror_packages(storage, &packages, |file_name| {
        client.download_archive(file_name)
    }))
}

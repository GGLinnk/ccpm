//! Installing what a build needs and does not find installed.

use ccpm_backend::PackageBackend;
use ccpm_manifest::{LockedSource, Lockfile};
use ccpm_resolver::pinned;

use crate::error::Result;
use crate::orchestrate::Replacement;

/// Install the registry packages of a resolution that no installed copy satisfies.
///
/// No other package is installed, so an installed copy of a locked version is left as it is.
/// Each installed package this replaces is reported before the installation.
pub(super) fn install_missing(
    backend: &dyn PackageBackend,
    resolution: &Lockfile,
    on_replacement: &(dyn Fn(&Replacement) + Sync),
) -> Result<()> {
    let mut missing = Vec::new();
    let mut replacements = Vec::new();
    for locked in resolution
        .packages
        .iter()
        .filter(|locked| matches!(locked.source, LockedSource::Registry { .. }))
    {
        let wanted = pinned(locked);
        match backend.installed(&wanted.name)? {
            Some(installed) if installed.matches(&wanted) => continue,
            Some(installed) => replacements.push(Replacement {
                installed,
                locked: wanted.clone(),
            }),
            None => {}
        }
        missing.push(wanted);
    }
    if missing.is_empty() {
        return Ok(());
    }
    for replacement in &replacements {
        tracing::warn!(
            package = %replacement.locked.name,
            installed = %replacement.installed.version,
            locked = %replacement.locked.version,
            "replacing an installed package",
        );
        on_replacement(replacement);
    }
    backend.install(&missing)?;
    Ok(())
}

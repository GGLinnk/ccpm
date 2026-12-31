//! Downloading, verifying, extracting, and recording packages.

mod extract;
mod installer;
mod ledger;
mod record;
mod verify;

pub(crate) use installer::{fetch_package, install};
pub use ledger::InstallLedger;
pub use record::{InstallResult, InstalledPackage};

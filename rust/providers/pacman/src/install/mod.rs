//! Downloading, verifying, extracting, and recording packages.

mod extract;
mod install_result;
mod installed_package;
mod installer;
mod ledger;
mod verify;

pub use install_result::InstallResult;
pub use installed_package::InstalledPackage;
pub(crate) use installer::{fetch_package, install};
pub use ledger::InstallLedger;

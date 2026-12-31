//! What a request designates a stored release by.

use ccpm_ccpkg::check_package_name;

use crate::validate::error::InputError;
use crate::validate::version::check_stored_version;

/// Refuse a name and version that cannot designate a stored release.
pub fn check_release(name: &str, version: &str) -> Result<(), InputError> {
    check_package_name("package name", name)?;
    check_stored_version(version)
}

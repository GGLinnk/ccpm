//! The versions the registry stores.

use semver::Version;

use crate::defaults::MAX_VERSION_BYTES;
use crate::validate::error::InputError;
use crate::validate::text::check_length;

/// The name of the field in errors.
const FIELD: &str = "version";

/// Refuse a version that cannot be part of a stored file name.
///
/// A mirrored version follows pacman rather than semantic versioning.
pub fn check_stored_version(version: &str) -> Result<(), InputError> {
    check_length(FIELD, version, MAX_VERSION_BYTES)?;
    match version
        .chars()
        .find(|&character| matches!(character, '/' | '\\') || character.is_control())
    {
        Some(character) => Err(InputError::VersionCharacter { character }),
        None => Ok(()),
    }
}

/// Refuse a published version that is not a semantic version.
///
/// One such version in an index stops every resolution of its package.
pub fn check_published_version(version: &str) -> Result<(), InputError> {
    check_stored_version(version)?;
    Version::parse(version)
        .map(|_| ())
        .map_err(InputError::NotSemver)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_semantic_version_and_a_mirrored_one() {
        assert!(check_published_version("1.2.3-rc.1+build").is_ok());
        assert!(check_stored_version("1:0.5.0-1").is_ok());
    }

    #[test]
    fn refuses_a_version_that_leaves_the_directory() {
        for version in ["..\\..\\x", "1/2", "1\n"] {
            assert!(
                matches!(
                    check_stored_version(version),
                    Err(InputError::VersionCharacter { .. }),
                ),
                "{version:?} was accepted",
            );
        }
    }

    #[test]
    fn refuses_to_publish_what_is_not_a_semantic_version() {
        assert!(matches!(
            check_published_version("1.0"),
            Err(InputError::NotSemver(_)),
        ));
    }
}

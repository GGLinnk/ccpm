//! The check of a package name against the grammar.

use ccpm_core::{windows_device, windows_drops_the_end};

use crate::package_name::constants::{
    MAX_REGISTRY_NAME_BYTES, NAME_PUNCTUATION, NAME_RESERVED_STARTS,
};
use crate::package_name::error::PackageNameError;

/// Refuse a `field` holding a name outside the grammar.
///
/// # Errors
///
/// The [`PackageNameError`] of the first rule `name` breaks.
pub fn check_package_name(field: &'static str, name: &str) -> Result<(), PackageNameError> {
    if name.is_empty() {
        return Err(PackageNameError::Empty { field });
    }
    if name.len() > MAX_REGISTRY_NAME_BYTES {
        return Err(PackageNameError::TooLong {
            field,
            maximum: MAX_REGISTRY_NAME_BYTES,
        });
    }
    if let Some(character) = name.chars().find(|&character| {
        !character.is_ascii_alphanumeric() && !NAME_PUNCTUATION.contains(&character)
    }) {
        return Err(PackageNameError::Character { field, character });
    }
    if let Some(character) = name.chars().next()
        && NAME_RESERVED_STARTS.contains(&character)
    {
        return Err(PackageNameError::Start { field, character });
    }
    if windows_drops_the_end(name) {
        return Err(PackageNameError::TrailingDot { field });
    }
    if let Some(device) = windows_device(name) {
        return Err(PackageNameError::Device { field, device });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_names_of_the_mirrored_packages() {
        for name in [
            "switch-glm",
            "switch-libjson-c",
            "devkitA64",
            "libstdc++",
            "a_b.c@1",
        ] {
            assert!(check_package_name("name", name).is_ok(), "{name}");
        }
    }

    #[test]
    fn refuses_what_could_leave_a_directory_or_split_a_character() {
        for name in [
            "../x", "a/b", "a\\b", "C:x", "aébc", "a b", "a\nb", "%2e%2e",
        ] {
            assert!(
                matches!(
                    check_package_name("name", name),
                    Err(PackageNameError::Character { .. } | PackageNameError::Start { .. }),
                ),
                "{name:?} was accepted",
            );
        }
    }

    #[test]
    fn refuses_a_name_starting_like_a_hidden_file_or_an_option() {
        for name in [".", "..", "..ab", ".hidden", "-flag"] {
            assert!(
                matches!(
                    check_package_name("name", name),
                    Err(PackageNameError::Start { .. }),
                ),
                "{name:?} was accepted",
            );
        }
    }

    #[test]
    fn refuses_a_name_too_long_to_name_an_archive() {
        let name = "n".repeat(MAX_REGISTRY_NAME_BYTES + 1);
        assert!(matches!(
            check_package_name("name", &name),
            Err(PackageNameError::TooLong { .. }),
        ));
    }

    #[test]
    fn refuses_a_name_that_is_not_one_file_name_on_every_host() {
        for name in ["nul", "CON", "Com1.txt", "lpt9", "aux.tar"] {
            assert!(
                matches!(
                    check_package_name("name", name),
                    Err(PackageNameError::Device { .. }),
                ),
                "{name:?} was accepted",
            );
        }
        assert!(matches!(
            check_package_name("name", "name."),
            Err(PackageNameError::TrailingDot { .. }),
        ));
    }

    #[test]
    fn refuses_an_empty_name() {
        assert!(matches!(
            check_package_name("name", ""),
            Err(PackageNameError::Empty { .. }),
        ));
    }
}

//! Whether a package name can name a file.

use crate::validate::ValidationError;
use crate::validate::constants::{
    FIRST_PRINTABLE_CHARACTER, FORBIDDEN_CHARACTERS, MAX_PACKAGE_NAME_BYTES, WINDOWS_DEVICE_NAMES,
};

/// Refuse a package name that is not exactly one path component on every supported host.
pub(super) fn check_package_name(name: &str) -> Result<(), ValidationError> {
    if name.trim().is_empty() {
        return Err(ValidationError::EmptyPackageName);
    }
    if name == "." || name == ".." {
        return Err(ValidationError::PackageNameIsDirectoryReference {
            name: name.to_owned(),
        });
    }
    if let Some(character) = name.chars().find(|character| {
        *character < FIRST_PRINTABLE_CHARACTER || FORBIDDEN_CHARACTERS.contains(character)
    }) {
        return Err(ValidationError::PackageNameForbiddenCharacter {
            name: name.to_owned(),
            character,
        });
    }
    // Windows drops a trailing dot or space, which would name another file.
    if name.ends_with(['.', ' ']) {
        return Err(ValidationError::PackageNameTrailingDotOrSpace {
            name: name.to_owned(),
        });
    }
    if let Some(device) = device_of(name) {
        return Err(ValidationError::PackageNameIsDevice {
            name: name.to_owned(),
            device,
        });
    }
    if name.len() > MAX_PACKAGE_NAME_BYTES {
        return Err(ValidationError::PackageNameTooLong {
            name: name.to_owned(),
            bytes: name.len(),
            maximum: MAX_PACKAGE_NAME_BYTES,
        });
    }
    Ok(())
}

/// The Windows device a file name stands for, when its part before the first dot names one.
fn device_of(name: &str) -> Option<&'static str> {
    let stem = name.split('.').next()?.trim_end_matches(' ');
    WINDOWS_DEVICE_NAMES
        .iter()
        .copied()
        .find(|device| stem.eq_ignore_ascii_case(device))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_names_that_are_one_file_name() {
        let longest = "n".repeat(MAX_PACKAGE_NAME_BYTES);
        for name in [
            "switch-libjson-c",
            "nxdisplaylib",
            "lib.core_2",
            ".hidden",
            "console",
            "bibliothèque",
            &longest,
        ] {
            assert!(check_package_name(name).is_ok(), "{name:?} was refused");
        }
    }

    #[test]
    fn refuses_a_directory_reference() {
        for name in [".", ".."] {
            assert!(matches!(
                check_package_name(name),
                Err(ValidationError::PackageNameIsDirectoryReference { .. }),
            ));
        }
    }

    #[test]
    fn refuses_separators_reserved_and_control_characters() {
        for (name, refused) in [
            ("boost/asio", '/'),
            ("boost\\asio", '\\'),
            ("x/../../victim", '/'),
            ("C:name", ':'),
            ("a<b", '<'),
            ("a>b", '>'),
            ("a\"b", '"'),
            ("a|b", '|'),
            ("a?b", '?'),
            ("a*b", '*'),
            ("a\0b", '\0'),
            ("a\u{1f}b", '\u{1f}'),
        ] {
            assert!(
                matches!(
                    check_package_name(name),
                    Err(ValidationError::PackageNameForbiddenCharacter { character, .. })
                        if character == refused,
                ),
                "{name:?} was accepted",
            );
        }
    }

    #[test]
    fn refuses_a_trailing_dot_or_space() {
        for name in ["name.", "name "] {
            assert!(matches!(
                check_package_name(name),
                Err(ValidationError::PackageNameTrailingDotOrSpace { .. }),
            ));
        }
    }

    #[test]
    fn refuses_a_windows_device_name_with_or_without_an_extension() {
        for (name, expected) in [
            ("con", "CON"),
            ("NUL.tar.gz", "NUL"),
            ("Com7", "COM7"),
            ("lpt²", "LPT²"),
            ("aux .a", "AUX"),
        ] {
            assert!(
                matches!(
                    check_package_name(name),
                    Err(ValidationError::PackageNameIsDevice { device, .. }) if device == expected,
                ),
                "{name:?} was accepted",
            );
        }
    }

    #[test]
    fn refuses_a_name_too_long_to_name_the_files_made_from_it() {
        let name = "n".repeat(MAX_PACKAGE_NAME_BYTES + 1);
        assert!(matches!(
            check_package_name(&name),
            Err(ValidationError::PackageNameTooLong { bytes, maximum, .. })
                if bytes == name.len() && maximum == MAX_PACKAGE_NAME_BYTES,
        ));
    }
}

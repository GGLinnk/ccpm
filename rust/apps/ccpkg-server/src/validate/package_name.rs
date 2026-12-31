//! The package names the registry can store and serve.
//!
//! The grammar is pacman's, which the mirrored packages follow.
//! Such a name is one file name on every host, and one URL segment without encoding.

use crate::defaults::{MAX_NAME_BYTES, NAME_PUNCTUATION, NAME_RESERVED_STARTS};
use crate::validate::error::InputError;
use crate::validate::text::check_length;

/// Refuse a `field` holding a name outside the grammar.
pub fn check_package_name(field: &'static str, name: &str) -> Result<(), InputError> {
    check_length(field, name, MAX_NAME_BYTES)?;
    if let Some(character) = name.chars().find(|&character| {
        !character.is_ascii_alphanumeric() && !NAME_PUNCTUATION.contains(&character)
    }) {
        return Err(InputError::NameCharacter { field, character });
    }
    if let Some(character) = name.chars().next()
        && NAME_RESERVED_STARTS.contains(&character)
    {
        return Err(InputError::NameStart { field, character });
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
            "../x",
            "a/b",
            "a\\b",
            "C:x",
            "aébc",
            "a b",
            "a\nb",
            "%2e%2e",
        ] {
            assert!(
                matches!(
                    check_package_name("name", name),
                    Err(InputError::NameCharacter { .. } | InputError::NameStart { .. }),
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
                    Err(InputError::NameStart { .. }),
                ),
                "{name:?} was accepted",
            );
        }
    }

    #[test]
    fn refuses_a_name_too_long_to_name_an_archive() {
        let name = "n".repeat(MAX_NAME_BYTES + 1);
        assert!(matches!(
            check_package_name("name", &name),
            Err(InputError::TooLong { .. }),
        ));
    }
}

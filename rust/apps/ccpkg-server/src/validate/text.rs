//! The bounds every text a client sends is held to.

use crate::validate::error::InputError;

/// Refuse a `field` that is empty or longer than `maximum` bytes.
pub fn check_length(field: &'static str, value: &str, maximum: usize) -> Result<(), InputError> {
    if value.is_empty() {
        return Err(InputError::Empty { field });
    }
    if value.len() > maximum {
        return Err(InputError::TooLong { field, maximum });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_a_text_between_one_byte_and_the_maximum() {
        assert!(check_length("version", "a", 2).is_ok());
        assert!(check_length("version", "ab", 2).is_ok());
        assert!(matches!(
            check_length("version", "", 2),
            Err(InputError::Empty { .. }),
        ));
        assert!(matches!(
            check_length("version", "abc", 2),
            Err(InputError::TooLong { maximum: 2, .. }),
        ));
    }
}

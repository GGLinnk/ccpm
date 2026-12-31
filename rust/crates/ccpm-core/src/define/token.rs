//! How a name reads inside a preprocessor define.

/// What the define of every active feature starts with.
const FEATURE_PREFIX: &str = "CCPM_FEATURE_";

/// The define announcing that the feature `name` is active.
pub fn feature_define(name: &str) -> String {
    format!("{FEATURE_PREFIX}{}", define_token(name))
}

/// A name as a part of a C preprocessor identifier.
///
/// ASCII letters are uppercased, and every character but a letter or a digit is `_`.
pub fn define_token(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feature_is_announced_under_its_name_as_an_identifier() {
        assert_eq!(feature_define("tls"), "CCPM_FEATURE_TLS");
        assert_eq!(feature_define("switch-curl"), "CCPM_FEATURE_SWITCH_CURL");
        assert_eq!(feature_define("c++20.1"), "CCPM_FEATURE_C__20_1");
    }
}

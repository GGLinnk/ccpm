//! How a name reads inside a preprocessor define.

/// What the define of a feature starts with, for the sources of its package.
const FEATURE_PREFIX: &str = "CCPM_FEATURE_";

/// What the define of a feature starts with when it names the package too.
const PACKAGE_PREFIX: &str = "CCPM_PACKAGE_";

/// What separates the package from the feature in a define naming both.
const FEATURE_INFIX: &str = "_FEATURE_";

/// The define announcing to a package that its feature `name` is active.
pub fn feature_define(name: &str) -> String {
    format!("{FEATURE_PREFIX}{}", define_token(name))
}

/// The define announcing that the feature `feature` of `package` is active.
///
/// It reads the same in every source, so it is the one a header may test.
pub fn package_feature_define(package: &str, feature: &str) -> String {
    format!(
        "{PACKAGE_PREFIX}{}{FEATURE_INFIX}{}",
        define_token(package),
        define_token(feature)
    )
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

    #[test]
    fn a_define_naming_the_package_starts_as_no_define_of_a_feature_alone() {
        let define = package_feature_define("net-lib", "tls");

        assert_eq!(define, "CCPM_PACKAGE_NET_LIB_FEATURE_TLS");
        assert!(!define.starts_with("CCPM_FEATURE_"));
    }
}

//! C and C++ language standards.
//!
//! A language standard selects the dialect of C or C++ the compiler targets,
//! the same role cargo's `edition` plays for Rust. C and C++ version their
//! language through ISO standards (and the GNU dialects that extend them), so
//! ccpm models the standard as a first-class version rather than a free
//! string. The value renders to a `-std=<name>` flag for GCC- and Clang-style
//! toolchains.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::model::language::Language;

/// A C or C++ language standard, such as `c17` or `gnu++20`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[non_exhaustive]
pub enum LanguageStandard {
    /// ISO C89 / C90.
    C89,
    /// ISO C99.
    C99,
    /// ISO C11.
    C11,
    /// ISO C17 / C18.
    C17,
    /// ISO C23.
    C23,
    /// GNU C89.
    Gnu89,
    /// GNU C99.
    Gnu99,
    /// GNU C11.
    Gnu11,
    /// GNU C17.
    Gnu17,
    /// GNU C23.
    Gnu23,
    /// ISO C++11.
    Cpp11,
    /// ISO C++14.
    Cpp14,
    /// ISO C++17.
    Cpp17,
    /// ISO C++20.
    Cpp20,
    /// ISO C++23.
    Cpp23,
    /// GNU C++11.
    GnuCpp11,
    /// GNU C++14.
    GnuCpp14,
    /// GNU C++17.
    GnuCpp17,
    /// GNU C++20.
    GnuCpp20,
    /// GNU C++23.
    GnuCpp23,
}

impl LanguageStandard {
    /// The `-std=` token for a GCC- or Clang-style compiler, without the
    /// `-std=` prefix (for example `gnu++17`).
    pub fn as_flag(self) -> &'static str {
        match self {
            LanguageStandard::C89 => "c89",
            LanguageStandard::C99 => "c99",
            LanguageStandard::C11 => "c11",
            LanguageStandard::C17 => "c17",
            LanguageStandard::C23 => "c23",
            LanguageStandard::Gnu89 => "gnu89",
            LanguageStandard::Gnu99 => "gnu99",
            LanguageStandard::Gnu11 => "gnu11",
            LanguageStandard::Gnu17 => "gnu17",
            LanguageStandard::Gnu23 => "gnu23",
            LanguageStandard::Cpp11 => "c++11",
            LanguageStandard::Cpp14 => "c++14",
            LanguageStandard::Cpp17 => "c++17",
            LanguageStandard::Cpp20 => "c++20",
            LanguageStandard::Cpp23 => "c++23",
            LanguageStandard::GnuCpp11 => "gnu++11",
            LanguageStandard::GnuCpp14 => "gnu++14",
            LanguageStandard::GnuCpp17 => "gnu++17",
            LanguageStandard::GnuCpp20 => "gnu++20",
            LanguageStandard::GnuCpp23 => "gnu++23",
        }
    }

    /// The language family the standard belongs to: [`Language::C`] for a C
    /// standard, [`Language::Cpp`] for a C++ standard.
    pub fn family(self) -> Language {
        if self.is_cpp() {
            Language::Cpp
        } else {
            Language::C
        }
    }

    /// Whether this is a C++ standard (as opposed to a C standard).
    pub fn is_cpp(self) -> bool {
        matches!(
            self,
            LanguageStandard::Cpp11
                | LanguageStandard::Cpp14
                | LanguageStandard::Cpp17
                | LanguageStandard::Cpp20
                | LanguageStandard::Cpp23
                | LanguageStandard::GnuCpp11
                | LanguageStandard::GnuCpp14
                | LanguageStandard::GnuCpp17
                | LanguageStandard::GnuCpp20
                | LanguageStandard::GnuCpp23
        )
    }
}

impl fmt::Display for LanguageStandard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_flag())
    }
}

impl FromStr for LanguageStandard {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        // `c90`/`c18` are common aliases for `c89`/`c17`.
        let standard = match value {
            "c89" | "c90" => LanguageStandard::C89,
            "c99" => LanguageStandard::C99,
            "c11" => LanguageStandard::C11,
            "c17" | "c18" => LanguageStandard::C17,
            "c23" => LanguageStandard::C23,
            "gnu89" | "gnu90" => LanguageStandard::Gnu89,
            "gnu99" => LanguageStandard::Gnu99,
            "gnu11" => LanguageStandard::Gnu11,
            "gnu17" | "gnu18" => LanguageStandard::Gnu17,
            "gnu23" => LanguageStandard::Gnu23,
            "c++11" => LanguageStandard::Cpp11,
            "c++14" => LanguageStandard::Cpp14,
            "c++17" => LanguageStandard::Cpp17,
            "c++20" => LanguageStandard::Cpp20,
            "c++23" => LanguageStandard::Cpp23,
            "gnu++11" => LanguageStandard::GnuCpp11,
            "gnu++14" => LanguageStandard::GnuCpp14,
            "gnu++17" => LanguageStandard::GnuCpp17,
            "gnu++20" => LanguageStandard::GnuCpp20,
            "gnu++23" => LanguageStandard::GnuCpp23,
            _ => {
                return Err(Error::UnknownStandard {
                    value: value.to_owned(),
                });
            }
        };
        Ok(standard)
    }
}

impl TryFrom<String> for LanguageStandard {
    type Error = Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<LanguageStandard> for String {
    fn from(standard: LanguageStandard) -> Self {
        standard.as_flag().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_renders_each_standard() {
        for (input, flag) in [
            ("c11", "c11"),
            ("c++20", "c++20"),
            ("gnu++17", "gnu++17"),
            ("gnu99", "gnu99"),
        ] {
            let standard: LanguageStandard = input.parse().unwrap();
            assert_eq!(standard.as_flag(), flag);
            assert_eq!(standard.to_string(), flag);
        }
    }

    #[test]
    fn accepts_common_aliases() {
        assert_eq!(
            "c90".parse::<LanguageStandard>().unwrap(),
            LanguageStandard::C89
        );
        assert_eq!(
            "c18".parse::<LanguageStandard>().unwrap(),
            LanguageStandard::C17
        );
    }

    #[test]
    fn rejects_unknown_standard() {
        let error = "c++99".parse::<LanguageStandard>().unwrap_err();
        assert!(matches!(error, Error::UnknownStandard { value } if value == "c++99"));
    }

    #[test]
    fn classifies_the_language_family() {
        assert_eq!(LanguageStandard::C17.family(), Language::C);
        assert!(!LanguageStandard::C17.is_cpp());
        assert_eq!(LanguageStandard::GnuCpp20.family(), Language::Cpp);
        assert!(LanguageStandard::GnuCpp20.is_cpp());
    }

    #[test]
    fn serializes_as_its_flag_token() {
        let standard = LanguageStandard::Cpp20;
        assert_eq!(serde_json::to_string(&standard).unwrap(), "\"c++20\"");
        assert_eq!(
            serde_json::from_str::<LanguageStandard>("\"c++20\"").unwrap(),
            standard,
        );
    }
}

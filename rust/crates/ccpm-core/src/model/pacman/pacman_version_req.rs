//! The requirement a pacman-versioned dependency is held to.

use std::cmp::Ordering;

use crate::error::Error;
use crate::model::PacmanVersion;

/// The comparison a pacman version requirement applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comparator {
    /// `=` - the version must equal the bound.
    Exact,
    /// `>=` - the version must be at least the bound.
    AtLeast,
    /// `<=` - the version must be at most the bound.
    AtMost,
    /// `>` - the version must exceed the bound.
    Greater,
    /// `<` - the version must precede the bound.
    Less,
}

/// A version requirement on a pacman-versioned dependency.
///
/// Written as a comparison operator and a version (`>=1.3`, `=2.0.0-1`); a
/// bare version with no operator is an exact match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacmanVersionReq {
    comparator: Comparator,
    bound: PacmanVersion,
}

impl PacmanVersionReq {
    /// Parse a requirement such as `>=1.3`, `<=2.0`, or a bare `1.3`.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let trimmed = text.trim();
        let (comparator, rest) = if let Some(rest) = trimmed.strip_prefix(">=") {
            (Comparator::AtLeast, rest)
        } else if let Some(rest) = trimmed.strip_prefix("<=") {
            (Comparator::AtMost, rest)
        } else if let Some(rest) = trimmed.strip_prefix('>') {
            (Comparator::Greater, rest)
        } else if let Some(rest) = trimmed.strip_prefix('<') {
            (Comparator::Less, rest)
        } else if let Some(rest) = trimmed.strip_prefix('=') {
            (Comparator::Exact, rest)
        } else {
            (Comparator::Exact, trimmed)
        };
        let bound = rest.trim();
        if bound.is_empty() {
            return Err(Error::InvalidVersionRequirement {
                value: text.to_owned(),
                reason: "the requirement names no version",
            });
        }
        Ok(PacmanVersionReq {
            comparator,
            bound: PacmanVersion::new(bound),
        })
    }

    /// Whether `version` satisfies this requirement.
    pub fn matches(&self, version: &PacmanVersion) -> bool {
        let ordering = version.cmp(&self.bound);
        match self.comparator {
            Comparator::Exact => ordering == Ordering::Equal,
            Comparator::AtLeast => ordering != Ordering::Less,
            Comparator::AtMost => ordering != Ordering::Greater,
            Comparator::Greater => ordering == Ordering::Greater,
            Comparator::Less => ordering == Ordering::Less,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(raw: &str) -> PacmanVersion {
        PacmanVersion::new(raw)
    }

    #[test]
    fn requirements_match_by_comparator() {
        let version = version("1.3.1-1");
        assert!(PacmanVersionReq::parse(">=1.3").unwrap().matches(&version));
        assert!(PacmanVersionReq::parse("<=2.0").unwrap().matches(&version));
        assert!(PacmanVersionReq::parse(">1.3.0").unwrap().matches(&version));
        assert!(!PacmanVersionReq::parse("<1.0").unwrap().matches(&version));
        assert!(
            PacmanVersionReq::parse("=1.3.1-1")
                .unwrap()
                .matches(&version)
        );
        assert!(!PacmanVersionReq::parse(">=2.0").unwrap().matches(&version));
    }

    #[test]
    fn a_bare_requirement_is_an_exact_match() {
        let requirement = PacmanVersionReq::parse("1.3.1-1").unwrap();
        assert!(requirement.matches(&version("1.3.1-1")));
        assert!(!requirement.matches(&version("1.3.1-2")));
    }

    #[test]
    fn rejects_a_requirement_without_a_version() {
        assert!(matches!(
            PacmanVersionReq::parse(">="),
            Err(Error::InvalidVersionRequirement { .. }),
        ));
    }
}

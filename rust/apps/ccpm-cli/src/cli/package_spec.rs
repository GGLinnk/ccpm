//! A package as the command line names it.

use std::str::FromStr;

use crate::cli::error::PackageSpecError;

/// A package, with the version written after its name when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageSpec {
    /// The full package name.
    pub name: String,
    /// The version requirement after the last `@`.
    pub version: Option<String>,
}

impl FromStr for PackageSpec {
    type Err = PackageSpecError;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        // The last `@` separates, since a name may hold one.
        let (name, version) = match written.rsplit_once('@') {
            Some((name, version)) => (name, Some(version)),
            None => (written, None),
        };
        if name.is_empty() {
            return Err(PackageSpecError::NoName);
        }
        if version.is_some_and(str::is_empty) {
            return Err(PackageSpecError::NoVersion);
        }
        Ok(PackageSpec {
            name: name.to_owned(),
            version: version.map(str::to_owned),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(written: &str) -> Result<PackageSpec, PackageSpecError> {
        written.parse()
    }

    #[test]
    fn separates_the_version_at_the_last_at_sign() {
        let written = spec("a@1@>=2.0").unwrap();

        assert_eq!(written.name, "a@1");
        assert_eq!(written.version.as_deref(), Some(">=2.0"));
        assert_eq!(spec("switch-glm").unwrap().version, None);
    }

    #[test]
    fn refuses_an_empty_name_or_version() {
        assert_eq!(spec("@1.0"), Err(PackageSpecError::NoName));
        assert_eq!(spec(""), Err(PackageSpecError::NoName));
        assert_eq!(spec("switch-glm@"), Err(PackageSpecError::NoVersion));
    }
}

//! A parsed package descriptor.
//!
//! Pacman `desc` entries are a sequence of `%KEY%` sections, each followed by
//! one or more value lines and terminated by a blank line. The format is
//! parsed directly: devkitPro's `dkp-pacman` emits entries (an `Unknown
//! Packager` field, mixed `%MD5SUM%`/`%SHA256SUM%`) that the strict ArchLinux
//! ALPM descriptor crates reject.

use std::collections::BTreeMap;

/// One package's metadata, as recorded in a repository sync database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageDesc {
    /// The package name.
    pub name: String,
    /// The package version string (`epoch:pkgver-pkgrel`).
    pub version: String,
    /// The package archive file name, relative to the repository base URL.
    pub file_name: String,
    /// The hex-encoded SHA-256 checksum of the package archive.
    pub sha256: String,
    /// The groups the package belongs to.
    pub groups: Vec<String>,
    /// The names of the package's runtime dependencies.
    pub depends: Vec<String>,
}

impl PackageDesc {
    /// Parse a descriptor from the text of one `desc` entry.
    ///
    /// Returns the name of the first required `%KEY%` section that is absent.
    pub(crate) fn parse(text: &str) -> Result<Self, &'static str> {
        let sections = parse_sections(text);
        let single = |key: &str| sections.get(key).and_then(|values| values.first()).cloned();
        let multi = |key: &str| sections.get(key).cloned().unwrap_or_default();
        Ok(PackageDesc {
            name: single("NAME").ok_or("NAME")?,
            version: single("VERSION").ok_or("VERSION")?,
            file_name: single("FILENAME").ok_or("FILENAME")?,
            sha256: single("SHA256SUM").ok_or("SHA256SUM")?,
            groups: multi("GROUPS"),
            depends: multi("DEPENDS")
                .iter()
                .map(|relation| dependency_name(relation))
                .filter(|name| !name.is_empty())
                .collect(),
        })
    }
}

/// Split a `desc` entry into its `%KEY%` sections and their value lines.
fn parse_sections(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(key) = line
            .strip_prefix('%')
            .and_then(|rest| rest.strip_suffix('%'))
        {
            current = Some(key.to_owned());
            sections.entry(key.to_owned()).or_default();
        } else if line.is_empty() {
            current = None;
        } else if let Some(key) = &current {
            sections
                .get_mut(key)
                .expect("the section was inserted with its header")
                .push(line.to_owned());
        }
    }
    sections
}

/// Extract the bare package name from a dependency relation string.
///
/// A pacman dependency may carry a version constraint (`glibc>=2.0`); only the
/// leading name is matched against the package index.
fn dependency_name(relation: &str) -> String {
    let end = relation.find(['<', '>', '=']).unwrap_or(relation.len());
    relation[..end].trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `desc` entry shaped like devkitPro's: `Unknown Packager`, an
    /// `%MD5SUM%` alongside `%SHA256SUM%`, and an `.xz` archive.
    pub(crate) const DEVKITPRO_DESC: &str = "%FILENAME%
switch-glm-1.0.1-1-any.pkg.tar.xz

%NAME%
switch-glm

%BASE%
switch-glm

%VERSION%
1.0.1-1

%GROUPS%
switch-portlibs

%CSIZE%
4634

%MD5SUM%
849b0c8db71a2b67ed249d1f065c5136

%SHA256SUM%
b5bb9d8014a0f9b1d61e21e796d78dccdf1352f23cd32812f4850b878ae4944c

%ARCH%
any

%PACKAGER%
Unknown Packager

%DEPENDS%
switch-libnx
switch-glm>=1.0

";

    #[test]
    fn parses_a_devkitpro_descriptor() {
        let desc = PackageDesc::parse(DEVKITPRO_DESC).unwrap();
        assert_eq!(desc.name, "switch-glm");
        assert_eq!(desc.version, "1.0.1-1");
        assert_eq!(desc.file_name, "switch-glm-1.0.1-1-any.pkg.tar.xz");
        assert_eq!(
            desc.sha256,
            "b5bb9d8014a0f9b1d61e21e796d78dccdf1352f23cd32812f4850b878ae4944c",
        );
        assert_eq!(desc.groups, ["switch-portlibs"]);
        // The version constraint on the second dependency is stripped.
        assert_eq!(desc.depends, ["switch-libnx", "switch-glm"]);
    }

    #[test]
    fn reports_the_first_missing_required_field() {
        assert_eq!(PackageDesc::parse("%NAME%\nx\n"), Err("VERSION"));
    }
}

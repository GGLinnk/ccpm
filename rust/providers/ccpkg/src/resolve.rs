//! Multi-version dependency resolution over the sparse index.
//!
//! Unlike the devkitPro pacman source (one version per package), the ccpkg
//! index carries every published version. Resolution picks a consistent set
//! with the `pubgrub` solver.

use std::collections::BTreeMap;

use pubgrub::{OfflineDependencyProvider, Ranges};
use semver::{Version, VersionReq};

use crate::error::{Error, Result};
use crate::index::IndexRecord;

/// The name of the virtual root package that seeds resolution.
///
/// An empty name never collides with a real package.
const ROOT: &str = "";

/// The index records of every package a resolve may touch, keyed by name.
pub type RecordSet = BTreeMap<String, Vec<IndexRecord>>;

/// Resolve a set of `(package, requirement)` roots against `records`.
///
/// Returns the chosen version of every package in the solution.
pub fn solve(records: &RecordSet, roots: &[(String, String)]) -> Result<BTreeMap<String, String>> {
    let mut provider = OfflineDependencyProvider::<String, Ranges<Version>>::new();

    // Register every published, non-yanked version of every known package.
    for (name, package_records) in records {
        for record in package_records {
            if record.yanked {
                continue;
            }
            let version = parse_version(name, &record.vers)?;
            let mut dependencies = Vec::with_capacity(record.deps.len());
            for dependency in &record.deps {
                dependencies.push((
                    dependency.name.clone(),
                    requirement_range(records, &dependency.name, &dependency.req)?,
                ));
            }
            provider.add_dependencies(name.clone(), version, dependencies);
        }
    }

    // Seed a virtual root that depends on each requested package.
    let root_version = Version::new(0, 0, 0);
    let mut root_dependencies = Vec::with_capacity(roots.len());
    for (name, requirement) in roots {
        root_dependencies.push((name.clone(), requirement_range(records, name, requirement)?));
    }
    provider.add_dependencies(ROOT.to_owned(), root_version.clone(), root_dependencies);

    let solution = pubgrub::resolve(&provider, ROOT.to_owned(), root_version).map_err(|error| {
        Error::Unresolvable {
            source: Box::new(error),
        }
    })?;

    Ok(solution
        .into_iter()
        .filter(|(name, _)| name != ROOT)
        .map(|(name, version)| (name, version.to_string()))
        .collect())
}

/// The set of `name`'s published versions that satisfy a requirement.
///
/// The constraint is expressed as the union of the available matching
/// versions, so no requirement-operator translation is needed.
fn requirement_range(
    records: &RecordSet,
    name: &str,
    requirement: &str,
) -> Result<Ranges<Version>> {
    let requirement = parse_requirement(name, requirement)?;
    let mut range = Ranges::empty();
    if let Some(package_records) = records.get(name) {
        for record in package_records {
            if record.yanked {
                continue;
            }
            let version = parse_version(name, &record.vers)?;
            if requirement.matches(&version) {
                range = range.union(&Ranges::singleton(version));
            }
        }
    }
    Ok(range)
}

/// Parse a semantic version, attributing a failure to its package.
fn parse_version(package: &str, value: &str) -> Result<Version> {
    Version::parse(value).map_err(|_| Error::InvalidVersion {
        package: package.to_owned(),
        value: value.to_owned(),
    })
}

/// Parse a semantic-version requirement, attributing a failure to its package.
fn parse_requirement(package: &str, value: &str) -> Result<VersionReq> {
    VersionReq::parse(value).map_err(|_| Error::InvalidRequirement {
        package: package.to_owned(),
        value: value.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::IndexDependency;

    fn record(vers: &str, deps: &[(&str, &str)]) -> IndexRecord {
        IndexRecord {
            name: String::new(),
            vers: vers.to_owned(),
            deps: deps
                .iter()
                .map(|(name, req)| IndexDependency {
                    name: (*name).to_owned(),
                    req: (*req).to_owned(),
                })
                .collect(),
            cksum: "0".repeat(64),
            links: None,
            yanked: false,
        }
    }

    #[test]
    fn picks_the_highest_version_satisfying_the_requirement() {
        let mut records = RecordSet::new();
        records.insert(
            "glm".to_owned(),
            vec![
                record("1.0.0", &[]),
                record("1.2.0", &[]),
                record("2.0.0", &[]),
            ],
        );
        let solution = solve(&records, &[("glm".to_owned(), ">=1.0, <2.0".to_owned())]).unwrap();
        assert_eq!(solution.get("glm").map(String::as_str), Some("1.2.0"));
    }

    #[test]
    fn resolves_a_transitive_dependency() {
        let mut records = RecordSet::new();
        records.insert(
            "app-lib".to_owned(),
            vec![record("1.0.0", &[("mathx", "^1")])],
        );
        records.insert(
            "mathx".to_owned(),
            vec![record("1.0.0", &[]), record("1.4.0", &[])],
        );
        let solution = solve(&records, &[("app-lib".to_owned(), "*".to_owned())]).unwrap();
        assert_eq!(solution.get("app-lib").map(String::as_str), Some("1.0.0"));
        assert_eq!(solution.get("mathx").map(String::as_str), Some("1.4.0"));
    }

    #[test]
    fn skips_yanked_versions() {
        let mut records = RecordSet::new();
        let mut yanked = record("2.0.0", &[]);
        yanked.yanked = true;
        records.insert("glm".to_owned(), vec![record("1.0.0", &[]), yanked]);
        let solution = solve(&records, &[("glm".to_owned(), "*".to_owned())]).unwrap();
        assert_eq!(solution.get("glm").map(String::as_str), Some("1.0.0"));
    }

    #[test]
    fn reports_an_unsatisfiable_requirement() {
        let mut records = RecordSet::new();
        records.insert("glm".to_owned(), vec![record("1.0.0", &[])]);
        assert!(matches!(
            solve(&records, &[("glm".to_owned(), ">=9.0".to_owned())]),
            Err(Error::Unresolvable { .. }),
        ));
    }
}

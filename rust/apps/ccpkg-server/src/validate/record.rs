//! What a version record must hold to enter the registry.

use std::collections::HashSet;

use ccpm_ccpkg::{IndexDependency, IndexRecord, MAX_REGISTRY_NAME_BYTES, check_package_name};

use crate::defaults::MAX_REQUIREMENT_BYTES;
use crate::validate::error::InputError;
use crate::validate::text::check_length;
use crate::validate::version::check_stored_version;

/// Refuse a record whose name or version cannot name a file, or whose other texts are out of bounds.
pub fn check_record(record: &IndexRecord) -> Result<(), InputError> {
    check_package_name("package name", &record.name)?;
    check_stored_version(&record.vers)?;
    check_edges(&record.deps, record.links.as_deref())
}

/// Refuse dependencies and a linker name the registry does not serve.
pub fn check_edges(
    dependencies: &[IndexDependency],
    links: Option<&str>,
) -> Result<(), InputError> {
    for dependency in dependencies {
        check_package_name("dependency name", &dependency.name)?;
        check_length(
            "dependency requirement",
            &dependency.req,
            MAX_REQUIREMENT_BYTES,
        )?;
    }
    if let Some(links) = links {
        check_length("linker name", links, MAX_REGISTRY_NAME_BYTES)?;
    }
    Ok(())
}

/// Refuse a dependency named more than once, letter case ignored, as two such names are one package.
pub fn check_named_once(dependencies: &[IndexDependency]) -> Result<(), InputError> {
    let mut seen = HashSet::new();
    match dependencies
        .iter()
        .find(|dependency| !seen.insert(dependency.name.to_ascii_lowercase()))
    {
        Some(repeated) => Err(InputError::RepeatedDependency {
            name: repeated.name.clone(),
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str, version: &str) -> IndexRecord {
        IndexRecord {
            name: name.to_owned(),
            vers: version.to_owned(),
            deps: Vec::new(),
            cksum: "00".to_owned(),
            links: None,
            yanked: false,
        }
    }

    fn dependency(name: &str) -> IndexDependency {
        IndexDependency {
            name: name.to_owned(),
            req: "*".to_owned(),
        }
    }

    #[test]
    fn refuses_a_record_that_would_name_a_file_elsewhere() {
        for (name, version) in [
            ("../../../escaped", "1.0.0"),
            ("a", "../1.0.0"),
            ("nul", "1.0.0"),
        ] {
            assert!(
                check_record(&record(name, version)).is_err(),
                "{name} {version}"
            );
        }
        assert!(check_record(&record("switch-glm", "1:0.5.0-1")).is_ok());
    }

    #[test]
    fn refuses_a_dependency_or_linker_name_out_of_bounds() {
        let mut with_dependency = record("a", "1.0.0");
        with_dependency.deps = vec![dependency("../b")];
        let mut with_links = record("a", "1.0.0");
        with_links.links = Some(String::new());

        assert!(check_record(&with_dependency).is_err());
        assert!(check_record(&with_links).is_err());
    }

    #[test]
    fn refuses_a_dependency_named_twice_whatever_its_case() {
        for names in [["b", "b"], ["b", "B"]] {
            let dependencies = names.map(dependency);

            assert!(
                matches!(
                    check_named_once(&dependencies),
                    Err(InputError::RepeatedDependency { .. }),
                ),
                "{names:?} was accepted",
            );
        }
        assert!(check_named_once(&["b", "c"].map(dependency)).is_ok());
    }
}

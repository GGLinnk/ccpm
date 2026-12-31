//! Adding each package of a repository to the registry.

use std::collections::BTreeSet;

use ccpm_ccpkg::{IndexDependency, IndexRecord};
use ccpm_checksum::verify_sha256;
use ccpm_pacman::PackageDesc;

use crate::mirror::constants::ANY_VERSION;
use crate::mirror::error::PackageError;
use crate::mirror::package_failure::PackageFailure;
use crate::mirror::report::MirrorReport;
use crate::storage::{AddOutcome, Storage};
use crate::validate::check_record;

/// Mirror `packages` into `storage`, reading each archive through `download`.
///
/// A package that fails is reported and the others are still mirrored.
pub(super) fn mirror_packages(
    storage: &Storage,
    packages: &[PackageDesc],
    download: impl Fn(&str) -> ccpm_pacman::Result<Vec<u8>>,
) -> MirrorReport {
    let mut report = MirrorReport::default();
    for package in packages {
        match mirror_package(storage, package, &download) {
            Ok(AddOutcome::Added) => {
                tracing::debug!(
                    package = %package.name,
                    version = %package.version,
                    "mirrored version",
                );
                report.mirrored += 1;
            }
            Ok(_) => report.already_present += 1,
            Err(cause) => {
                tracing::warn!(
                    package = %package.name,
                    version = %package.version,
                    error = ?cause,
                    "package not mirrored",
                );
                report.failures.push(PackageFailure {
                    package: package.name.clone(),
                    version: package.version.clone(),
                    cause,
                });
            }
        }
    }
    report
}

/// Mirror one package, returning whether it was added or already held.
fn mirror_package(
    storage: &Storage,
    package: &PackageDesc,
    download: impl Fn(&str) -> ccpm_pacman::Result<Vec<u8>>,
) -> Result<AddOutcome, PackageError> {
    let record = record_of(package);
    // Checked before the name is used to read the index, or to download anything.
    check_record(&record).map_err(PackageError::Refused)?;
    // A lock-free pre-check skips downloading a version already held.
    let held = storage
        .read_index(&record.name)
        .map_err(PackageError::Storage)?;
    if held
        .iter()
        .any(|existing| existing.name == record.name && existing.vers == record.vers)
    {
        return Ok(AddOutcome::AlreadyPresent);
    }
    let archive = download(&package.file_name).map_err(PackageError::Download)?;
    verify_sha256(&archive, &package.sha256).map_err(|mismatch| PackageError::Checksum {
        expected: mismatch.expected,
        computed: mismatch.computed,
    })?;
    match storage
        .add_version(record, &archive)
        .map_err(PackageError::Storage)?
    {
        AddOutcome::NameTaken { existing } => Err(PackageError::NameTaken { existing }),
        AddOutcome::Refused(refused) => Err(PackageError::Refused(refused)),
        outcome => Ok(outcome),
    }
}

/// The index record of a repository package.
fn record_of(package: &PackageDesc) -> IndexRecord {
    // Once each: a repository may state two constraints on one dependency.
    let dependencies: BTreeSet<&String> = package.depends.iter().collect();
    IndexRecord {
        name: package.name.clone(),
        vers: package.version.clone(),
        deps: dependencies
            .into_iter()
            .map(|name| IndexDependency {
                name: name.clone(),
                req: ANY_VERSION.to_owned(),
            })
            .collect(),
        cksum: package.sha256.clone(),
        links: None,
        yanked: false,
    }
}

#[cfg(test)]
mod tests {
    use ccpm_checksum::sha256_hex;

    use super::*;

    fn package(name: &str, depends: &[&str], sha256: String) -> PackageDesc {
        PackageDesc {
            name: name.to_owned(),
            version: "1.0.0-1".to_owned(),
            file_name: format!("{name}.pkg.tar.zst"),
            sha256,
            groups: Vec::new(),
            depends: depends.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    fn good(name: &str) -> PackageDesc {
        package(name, &[], sha256_hex(b"archive"))
    }

    /// The repository serves the same archive for every file but the one of `gone`.
    fn download(file_name: &str) -> ccpm_pacman::Result<Vec<u8>> {
        if file_name.starts_with("gone") {
            Err(ccpm_pacman::Error::NoRepositoriesConfigured)
        } else {
            Ok(b"archive".to_vec())
        }
    }

    #[test]
    fn a_bad_package_ends_no_run_and_hides_no_other() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(&temp.path().join("data")).unwrap();
        let packages = [
            good("../../../escaped"),
            good("gone"),
            package("mismatched", &[], "0".repeat(64)),
            good("switch-glm"),
        ];

        let report = mirror_packages(&storage, &packages, download);

        assert_eq!(report.mirrored, 1);
        assert_eq!(storage.list_packages().unwrap(), ["switch-glm"]);
        let causes: Vec<(&str, bool)> = report
            .failures
            .iter()
            .map(|failure| (failure.package.as_str(), failure.cause.is_lasting()))
            .collect();
        assert_eq!(
            causes,
            [
                ("../../../escaped", true),
                ("gone", false),
                ("mismatched", false),
            ],
        );
        assert!(report.worth_retrying());
        assert!(!temp.path().join("escaped").exists());
    }

    #[test]
    fn a_package_the_registry_cannot_store_is_no_reason_to_retry() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();

        let report = mirror_packages(&storage, &[good("nul")], download);

        assert_eq!(report.failures.len(), 1);
        assert!(!report.worth_retrying());
    }

    #[test]
    fn records_each_dependency_once() {
        let temp = tempfile::TempDir::new().unwrap();
        let storage = Storage::open(temp.path()).unwrap();
        let twice = package("a", &["b", "c", "b"], sha256_hex(b"archive"));

        mirror_packages(&storage, &[twice], download);

        let dependencies: Vec<String> = storage.read_index("a").unwrap()[0]
            .deps
            .iter()
            .map(|dependency| dependency.name.clone())
            .collect();
        assert_eq!(dependencies, ["b", "c"]);
    }
}

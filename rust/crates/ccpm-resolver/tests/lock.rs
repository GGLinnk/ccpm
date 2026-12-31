//! Resolution held to what a lockfile records.

use std::path::Path;

use ccpm_backend::{PackageBackend, PackageMeta, PinnedPackage, Result as BackendResult};
use ccpm_core::{BackendKind, Target};
use ccpm_manifest::{LockedSource, Lockfile, Manifest};
use ccpm_resolver::{Error, LockedPackageUnavailable, Result, resolve, resolve_from_lock};

/// A package source offering one version of each of its packages, and what is installed from it.
struct Source {
    offered: Vec<PackageMeta>,
    installed: Vec<PinnedPackage>,
    /// Whether it can be reached to say what it offers.
    reachable: bool,
}

impl Source {
    /// A source offering these packages, none of which is installed.
    fn offering(offered: Vec<PackageMeta>) -> Self {
        Source {
            offered,
            installed: Vec::new(),
            reachable: true,
        }
    }

    /// The same source with these copies installed.
    fn holding(mut self, installed: &[PackageMeta]) -> Self {
        self.installed = installed
            .iter()
            .map(|meta| PinnedPackage {
                name: meta.name.clone(),
                version: meta.version.clone(),
                checksum: meta.checksum.clone(),
            })
            .collect();
        self
    }
}

impl PackageBackend for Source {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }
    fn refresh_indexes(&self) -> BackendResult<()> {
        Ok(())
    }
    fn search(&self, _query: &str) -> BackendResult<Vec<PackageMeta>> {
        Ok(Vec::new())
    }
    fn resolved_meta(&self, name: &str) -> BackendResult<Option<PackageMeta>> {
        if !self.reachable {
            return Err(ccpm_backend::Error::Plugin {
                message: format!("the source cannot say what it offers of {name}"),
            });
        }
        Ok(self.offered.iter().find(|meta| meta.name == name).cloned())
    }
    fn installed(&self, name: &str) -> BackendResult<Option<PinnedPackage>> {
        Ok(self
            .installed
            .iter()
            .find(|copy| copy.name == name)
            .cloned())
    }
    fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
        Ok(())
    }
    fn install(&self, _packages: &[PinnedPackage]) -> BackendResult<()> {
        Ok(())
    }
}

/// A package as a source offers it, its checksum made from its version.
fn offered(name: &str, version: &str, depends: &[&str]) -> PackageMeta {
    PackageMeta {
        name: name.to_owned(),
        version: version.to_owned(),
        checksum: Some(format!("sum-of-{version}")),
        depends: depends.iter().map(|name| (*name).to_owned()).collect(),
    }
}

/// An application with these `[dependencies]` lines.
fn application(dependencies: &str) -> Manifest {
    Manifest::from_toml_str(&format!(
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
         [dependencies]\n{dependencies}"
    ))
    .unwrap()
}

fn switch() -> Target {
    Target::new("switch").unwrap()
}

/// Resolve an application against `source`, held to `held`.
fn resolved(dependencies: &str, source: &Source, held: &Lockfile) -> Result<Lockfile> {
    resolve(
        &application(dependencies),
        Path::new("."),
        &switch(),
        source,
        held,
    )
}

/// What an application first locks against `source`.
fn locked(dependencies: &str, source: &Source) -> Lockfile {
    resolved(dependencies, source, &Lockfile::default()).unwrap()
}

/// Each locked package as its name and version.
fn versions(lockfile: &Lockfile) -> Vec<(&str, &str)> {
    lockfile
        .packages
        .iter()
        .map(|package| (package.name.as_str(), package.version.as_str()))
        .collect()
}

/// The packages a resolution found it cannot be served.
fn unavailable(result: Result<Lockfile>) -> Vec<LockedPackageUnavailable> {
    match result {
        Err(Error::LockedPackagesUnavailable { packages }) => packages,
        other => panic!("expected unavailable locked packages, got {other:?}"),
    }
}

fn moved(package: &str, locked: &str, offered: &str) -> LockedPackageUnavailable {
    LockedPackageUnavailable::VersionMoved {
        package: package.to_owned(),
        locked: vec![locked.to_owned()],
        offered: offered.to_owned(),
        installed: None,
    }
}

#[test]
fn an_unchanged_source_gives_the_locked_entries_again() {
    let source = Source::offering(vec![
        offered("deko3d", "0.5.0-1", &["libnx"]),
        offered("libnx", "4.12.0-1", &[]),
    ]);
    let held = locked("deko3d = {}\n", &source);

    let again = resolved("deko3d = {}\n", &source, &held).unwrap();

    assert_eq!(again, held);
}

#[test]
fn a_moved_source_is_refused_naming_every_version_on_both_sides() {
    let first = Source::offering(vec![
        offered("deko3d", "0.5.0-1", &["libnx"]),
        offered("libnx", "4.12.0-1", &[]),
    ]);
    let held = locked("deko3d = {}\n", &first);
    let later = Source::offering(vec![
        offered("deko3d", "0.5.0-2", &["libnx"]),
        offered("libnx", "4.13.0-1", &[]),
    ]);

    let result = resolved("deko3d = {}\n", &later, &held);

    assert_eq!(
        unavailable(result),
        [
            moved("deko3d", "0.5.0-1", "0.5.0-2"),
            moved("libnx", "4.12.0-1", "4.13.0-1"),
        ],
    );
}

#[test]
fn the_refusal_reads_as_both_versions() {
    let held = locked(
        "glm = {}\n",
        &Source::offering(vec![offered("glm", "1.0.0-1", &[])]),
    );
    let later = Source::offering(vec![offered("glm", "1.1.0-1", &[])]);

    let error = resolved("glm = {}\n", &later, &held).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("glm: ccpm.lock holds 1.0.0-1, but the package source offers only 1.1.0-1"),
        "{error}",
    );
}

#[test]
fn a_new_dependency_leaves_the_locked_ones_as_they_are() {
    let glm = Source::offering(vec![offered("glm", "1.0.0-1", &[])]);
    let held = locked("glm = {}\n", &glm);
    let more = Source::offering(vec![
        offered("glm", "1.0.0-1", &[]),
        offered("zlib", "1.3-1", &[]),
    ]);

    let lockfile = resolved("glm = {}\nzlib = {}\n", &more, &held).unwrap();

    assert_eq!(versions(&lockfile), [("glm", "1.0.0-1"), ("zlib", "1.3-1")]);
}

#[test]
fn a_requirement_the_locked_version_fails_releases_that_package_alone() {
    let first = Source::offering(vec![
        offered("glm", "1.0.0-1", &[]),
        offered("zlib", "1.3-1", &[]),
    ]);
    let held = locked("glm = {}\nzlib = {}\n", &first);
    let later = Source::offering(vec![
        offered("glm", "2.0.0-1", &["libnx"]),
        offered("zlib", "1.3-1", &[]),
        offered("libnx", "4.12.0-1", &[]),
    ]);

    let lockfile = resolved("glm = \">=2.0\"\nzlib = {}\n", &later, &held).unwrap();

    assert_eq!(
        versions(&lockfile),
        [("glm", "2.0.0-1"), ("libnx", "4.12.0-1"), ("zlib", "1.3-1"),],
    );
}

#[test]
fn a_locked_version_meeting_the_requirement_binds_even_when_the_offered_one_fails_it() {
    let held = locked(
        "glm = \"<2.0\"\n",
        &Source::offering(vec![offered("glm", "1.0.0-1", &[])]),
    );
    let later = Source::offering(vec![offered("glm", "2.0.0-1", &[])]);

    let result = resolved("glm = \"<2.0\"\n", &later, &held);

    assert_eq!(unavailable(result), [moved("glm", "1.0.0-1", "2.0.0-1")]);
}

#[test]
fn a_withdrawn_package_is_refused_naming_the_locked_version() {
    let held = locked(
        "glm = {}\n",
        &Source::offering(vec![offered("glm", "1.0.0-1", &[])]),
    );

    let result = resolved("glm = {}\n", &Source::offering(Vec::new()), &held);

    assert_eq!(
        unavailable(result),
        [LockedPackageUnavailable::Withdrawn {
            package: "glm".to_owned(),
            locked: vec!["1.0.0-1".to_owned()],
            installed: None,
        }],
    );
}

#[test]
fn a_locked_version_offered_with_another_checksum_is_refused() {
    let held = locked(
        "glm = {}\n",
        &Source::offering(vec![offered("glm", "1.0.0-1", &[])]),
    );
    let mut rebuilt = offered("glm", "1.0.0-1", &[]);
    rebuilt.checksum = Some("sum-of-another-archive".to_owned());

    let result = resolved("glm = {}\n", &Source::offering(vec![rebuilt]), &held);

    assert_eq!(
        unavailable(result),
        [LockedPackageUnavailable::ChecksumChanged {
            package: "glm".to_owned(),
            version: "1.0.0-1".to_owned(),
            locked: "sum-of-1.0.0-1".to_owned(),
            offered: "sum-of-another-archive".to_owned(),
            installed: None,
        }],
    );
}

#[test]
fn a_git_dependency_keeps_the_commit_locked_for_its_revision() {
    let dependency =
        "sprites = { git = \"https://example.invalid/sprites.git\", rev = \"main\" }\n";
    let source = Source::offering(Vec::new());
    let mut held = locked(dependency, &source);
    let LockedSource::Git { commit, .. } = &mut held.packages[0].source else {
        panic!("expected a git entry, got {held:?}");
    };
    *commit = Some("9fb47434745054e4b5416e48087a87ea91167a65".to_owned());

    let again = resolved(dependency, &source, &held).unwrap();
    let other_revision = resolved(&dependency.replace("main", "next"), &source, &held).unwrap();

    assert_eq!(again, held);
    assert!(matches!(
        &other_revision.packages[0].source,
        LockedSource::Git { commit: None, .. },
    ));
}

#[test]
fn the_lock_alone_gives_what_it_records_of_a_graph() {
    let held = locked(
        "deko3d = {}\n",
        &Source::offering(vec![
            offered("deko3d", "0.5.0-1", &["libnx"]),
            offered("libnx", "4.12.0-1", &[]),
        ]),
    );

    let graph = resolve_from_lock(
        &application("deko3d = \">=9\"\nnot-locked = {}\n"),
        Path::new("."),
        &switch(),
        &held,
    )
    .unwrap();

    assert_eq!(graph, held);
}

#[test]
fn an_installed_copy_of_the_locked_version_binds_whatever_the_source_serves() {
    let first = [
        offered("deko3d", "0.5.0-1", &["libnx"]),
        offered("libnx", "4.12.0-1", &[]),
    ];
    let held = locked("deko3d = {}\n", &Source::offering(first.to_vec()));

    let moved = Source::offering(vec![offered("deko3d", "0.6.0-1", &[])]).holding(&first);
    let mut unreachable = Source::offering(Vec::new()).holding(&first);
    unreachable.reachable = false;

    for source in [moved, unreachable] {
        assert_eq!(resolved("deko3d = {}\n", &source, &held).unwrap(), held);
    }
}

#[test]
fn what_an_installed_copy_depends_on_is_taken_from_the_source_when_it_is_missing() {
    let first = [
        offered("deko3d", "0.5.0-1", &["libnx"]),
        offered("libnx", "4.12.0-1", &[]),
    ];
    let held = locked("deko3d = {}\n", &Source::offering(first.to_vec()));
    let source = Source::offering(vec![first[1].clone()]).holding(&first[..1]);

    assert_eq!(resolved("deko3d = {}\n", &source, &held).unwrap(), held);
}

#[test]
fn a_refusal_names_the_installed_version_when_there_is_one() {
    let held = locked(
        "glm = {}\n",
        &Source::offering(vec![offered("glm", "1.0.0-1", &[])]),
    );
    let other = Source::offering(vec![offered("glm", "1.1.0-1", &[])]).holding(&[offered(
        "glm",
        "0.9.0-1",
        &[],
    )]);

    let error = resolved("glm = {}\n", &other, &held).unwrap_err();

    assert!(
        error.to_string().contains("0.9.0-1 is installed"),
        "{error}"
    );
}

#[test]
fn an_installed_copy_does_not_keep_a_version_the_manifest_refuses() {
    let first = [offered("glm", "1.0.0-1", &[])];
    let held = locked("glm = {}\n", &Source::offering(first.to_vec()));
    let source = Source::offering(vec![offered("glm", "2.0.0-1", &[])]).holding(&first);

    let lockfile = resolved("glm = \">=2.0\"\n", &source, &held).unwrap();

    assert_eq!(versions(&lockfile), [("glm", "2.0.0-1")]);
}

#[test]
fn an_installed_copy_with_another_checksum_is_not_the_locked_one() {
    let held = locked(
        "glm = {}\n",
        &Source::offering(vec![offered("glm", "1.0.0-1", &[])]),
    );
    let mut rebuilt = offered("glm", "1.0.0-1", &[]);
    rebuilt.checksum = Some("sum-of-another-archive".to_owned());
    let source = Source::offering(vec![rebuilt.clone()]).holding(&[rebuilt]);

    let result = resolved("glm = {}\n", &source, &held);

    assert_eq!(
        unavailable(result),
        [LockedPackageUnavailable::ChecksumChanged {
            package: "glm".to_owned(),
            version: "1.0.0-1".to_owned(),
            locked: "sum-of-1.0.0-1".to_owned(),
            offered: "sum-of-another-archive".to_owned(),
            installed: Some("1.0.0-1".to_owned()),
        }],
    );
}

//! Dependency graph resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ccpm_backend::PackageBackend;
use ccpm_core::{PacmanVersion, PacmanVersionReq, Target};
use ccpm_manifest::{
    Dependency, LOCKFILE_VERSION, LockedPackage, LockedSource, Lockfile, Manifest,
};

use crate::error::{Error, Result};

/// Resolve a manifest's dependency graph into a lockfile.
///
/// The effective dependencies are the global `[dependencies]` table overlaid
/// with the build target's `[targets.<target>.dependencies]` entries. Registry
/// dependencies are resolved by their full package name verbatim and verified
/// against `package_backend`, walking their transitive dependencies. Path
/// dependencies are read recursively from disk. Git dependencies are locked
/// without transitive resolution; they are recorded so `ccpm.lock` and
/// `ccpm tree` are complete.
pub fn resolve(
    root_manifest: &Manifest,
    root_dir: &Path,
    target: &Target,
    package_backend: &dyn PackageBackend,
) -> Result<Lockfile> {
    let _span = tracing::info_span!("resolve", target = %target.as_str()).entered();
    let mut walker = Walker {
        target,
        package_backend,
        resolved: BTreeMap::new(),
        visiting: BTreeSet::new(),
    };
    walker.resolve_manifest_dependencies(root_manifest, root_dir)?;
    let packages: Vec<LockedPackage> = walker.resolved.into_values().collect();
    tracing::info!(packages = packages.len(), "resolved dependency graph");
    Ok(Lockfile {
        version: LOCKFILE_VERSION,
        packages,
    })
}

/// Depth-first dependency-graph walker.
struct Walker<'a> {
    target: &'a Target,
    package_backend: &'a dyn PackageBackend,
    resolved: BTreeMap<String, LockedPackage>,
    visiting: BTreeSet<String>,
}

impl Walker<'_> {
    /// Resolve a manifest's effective dependencies for the build target: its
    /// global `[dependencies]` overlaid with the target's overlay.
    fn resolve_manifest_dependencies(
        &mut self,
        manifest: &Manifest,
        manifest_dir: &Path,
    ) -> Result<Vec<String>> {
        let dependencies = manifest.dependencies_for(self.target);
        self.resolve_dependencies(&dependencies, manifest_dir)
    }

    /// Resolve every entry of a `[dependencies]` table, returning the sorted
    /// names of the direct dependencies.
    fn resolve_dependencies(
        &mut self,
        dependencies: &BTreeMap<String, Dependency>,
        manifest_dir: &Path,
    ) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for (key, dependency) in dependencies {
            let name = match dependency {
                Dependency::Version(_) | Dependency::Registry(_) => {
                    self.resolve_registry(key, dependency.version())?
                }
                Dependency::Path(path) => self.resolve_path(
                    key,
                    &manifest_dir.join(&path.path),
                    path.path.display().to_string(),
                )?,
                Dependency::Git(git) => self.resolve_git(key, &git.git, git.rev.as_deref()),
            };
            names.push(name);
        }
        names.sort();
        names.dedup();
        Ok(names)
    }

    /// Resolve a registry dependency by its full package name, verbatim.
    ///
    /// The dependency key is the full real package name; it is looked up
    /// directly against the package backend with no prefixing or truncation.
    /// `requirement` is the version requirement the manifest declared, when
    /// any; transitive dependencies carry none.
    fn resolve_registry(&mut self, package: &str, requirement: Option<&str>) -> Result<String> {
        if self.resolved.contains_key(package) {
            return Ok(package.to_owned());
        }
        if self.visiting.contains(package) {
            return Err(Error::DependencyCycle {
                package: package.to_owned(),
            });
        }

        let meta = self
            .package_backend
            .resolved_meta(package)?
            .ok_or_else(|| Error::PackageNotFound {
                package: package.to_owned(),
            })?;
        let version = meta.version;
        let checksum = meta.checksum;
        let transitive = meta.depends;

        // The package backend reports a single available version. Verify the
        // declared requirement against it; sources that retain only the
        // current version cannot satisfy a requirement it fails.
        if let Some(requirement) = requirement {
            let parsed = PacmanVersionReq::parse(requirement).map_err(|source| {
                Error::InvalidVersionRequirement {
                    dependency: package.to_owned(),
                    source,
                }
            })?;
            if !parsed.matches(&PacmanVersion::new(version.as_str())) {
                return Err(Error::VersionUnavailable {
                    dependency: package.to_owned(),
                    requirement: requirement.to_owned(),
                    available: version,
                });
            }
        }

        self.visiting.insert(package.to_owned());
        let mut dependencies = Vec::new();
        for dependency in &transitive {
            dependencies.push(self.resolve_registry(dependency, None)?);
        }
        self.visiting.remove(package);
        dependencies.sort();
        dependencies.dedup();

        tracing::debug!(
            package,
            version = %version,
            dependencies = dependencies.len(),
            "resolved registry package",
        );
        self.resolved.insert(
            package.to_owned(),
            LockedPackage {
                name: package.to_owned(),
                version,
                checksum,
                dependencies,
                source: LockedSource::Registry {
                    registry: package.to_owned(),
                },
            },
        );
        Ok(package.to_owned())
    }

    /// Resolve a path dependency, reading and recursing into its manifest.
    fn resolve_path(&mut self, key: &str, dep_dir: &Path, path: String) -> Result<String> {
        let manifest_path = dep_dir.join("ccpm.toml");
        let manifest = Manifest::from_path(&manifest_path)?;
        let package =
            manifest
                .package
                .as_ref()
                .ok_or_else(|| Error::PathDependencyNotAPackage {
                    dependency: key.to_owned(),
                    manifest_path: manifest_path.clone(),
                })?;
        let name = package.name.clone();
        let version = package.version.to_string();

        if self.resolved.contains_key(&name) {
            return Ok(name);
        }
        if self.visiting.contains(&name) {
            return Err(Error::DependencyCycle { package: name });
        }

        self.visiting.insert(name.clone());
        let dependencies = self.resolve_manifest_dependencies(&manifest, dep_dir)?;
        self.visiting.remove(&name);

        tracing::debug!(package = %name, version = %version, "resolved path dependency");
        self.resolved.insert(
            name.clone(),
            LockedPackage {
                name: name.clone(),
                version,
                checksum: None,
                dependencies,
                source: LockedSource::Path { path: path.into() },
            },
        );
        Ok(name)
    }

    /// Lock a git dependency without walking its transitive graph.
    fn resolve_git(&mut self, key: &str, git: &str, rev: Option<&str>) -> String {
        let name = key.to_owned();
        let revision = rev.unwrap_or("HEAD").to_owned();
        tracing::debug!(package = %name, git, rev = %revision, "locked git dependency");
        self.resolved
            .entry(name.clone())
            .or_insert_with(|| LockedPackage {
                name: name.clone(),
                version: revision.clone(),
                checksum: None,
                dependencies: Vec::new(),
                source: LockedSource::Git {
                    git: git.to_owned(),
                    rev: revision,
                },
            });
        name
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ccpm_backend::{PackageBackend, PackageMeta, Result as BackendResult};
    use ccpm_core::BackendKind;
    use tempfile::TempDir;

    use super::*;

    /// An in-memory package backend resolving against a fixed package set.
    struct MockPackageBackend {
        packages: Vec<PackageMeta>,
    }

    impl MockPackageBackend {
        fn new<const N: usize>(packages: [PackageMeta; N]) -> Self {
            MockPackageBackend {
                packages: packages.into(),
            }
        }

        fn empty() -> Self {
            MockPackageBackend {
                packages: Vec::new(),
            }
        }
    }

    impl PackageBackend for MockPackageBackend {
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
            Ok(self.packages.iter().find(|meta| meta.name == name).cloned())
        }
        fn installed(&self, _name: &str) -> BackendResult<bool> {
            Ok(false)
        }
        fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
            Ok(())
        }
    }

    fn package(name: &str, depends: &[&str]) -> PackageMeta {
        PackageMeta {
            name: name.to_owned(),
            version: "1.0.0-1".to_owned(),
            checksum: None,
            depends: depends.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    fn manifest(text: &str) -> Manifest {
        Manifest::from_toml_str(text).expect("manifest parses")
    }

    #[test]
    fn resolves_registry_packages_with_transitive_dependencies() {
        let packages = MockPackageBackend::new([
            package("switch-deko3d", &["switch-glm"]),
            package("switch-glm", &[]),
        ]);
        // The dependency key is the full real package name, resolved verbatim.
        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nswitch-deko3d = { links = \"deko3d\" }\n",
        );

        let lockfile = resolve(
            &root,
            Path::new("."),
            &Target::new("switch").unwrap(),
            &packages,
        )
        .unwrap();

        assert_eq!(lockfile.packages.len(), 2);
        let deko3d = lockfile
            .packages
            .iter()
            .find(|package| package.name == "switch-deko3d")
            .unwrap();
        assert_eq!(deko3d.dependencies, ["switch-glm"]);
        assert!(
            lockfile
                .packages
                .iter()
                .any(|package| package.name == "switch-glm")
        );
    }

    #[test]
    fn a_satisfied_version_requirement_resolves() {
        let packages = MockPackageBackend::new([package("switch-glm", &[])]);
        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nswitch-glm = \">=1.0\"\n",
        );

        let lockfile = resolve(
            &root,
            Path::new("."),
            &Target::new("switch").unwrap(),
            &packages,
        )
        .unwrap();
        assert_eq!(lockfile.packages.len(), 1);
    }

    #[test]
    fn an_unsatisfiable_version_requirement_reports_the_only_available_version() {
        let packages = MockPackageBackend::new([package("switch-glm", &[])]);
        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nswitch-glm = \">=2.0\"\n",
        );

        let error = resolve(
            &root,
            Path::new("."),
            &Target::new("switch").unwrap(),
            &packages,
        )
        .unwrap_err();
        assert!(matches!(
            &error,
            Error::VersionUnavailable { dependency, available, .. }
                if dependency == "switch-glm" && available == "1.0.0-1",
        ));
        assert!(error.to_string().contains("offers only"));
    }

    #[test]
    fn reports_a_missing_package() {
        let packages = MockPackageBackend::empty();
        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nswitch-deko3d = {}\n",
        );

        let error = resolve(
            &root,
            Path::new("."),
            &Target::new("switch").unwrap(),
            &packages,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            Error::PackageNotFound { package } if package == "switch-deko3d",
        ));
    }

    #[test]
    fn a_target_overlay_adds_a_dependency() {
        let packages = MockPackageBackend::new([package("switch-glm", &[])]);
        // The global table is empty; the switch overlay contributes the dep.
        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [targets.switch]\nbackends = [\"dkpm\"]\n\n\
             [targets.switch.dependencies]\nswitch-glm = {}\n",
        );

        let lockfile = resolve(
            &root,
            Path::new("."),
            &Target::new("switch").unwrap(),
            &packages,
        )
        .unwrap();
        assert_eq!(lockfile.packages.len(), 1);
        assert_eq!(lockfile.packages[0].name, "switch-glm");
    }

    #[test]
    fn resolves_a_path_dependency() {
        let temp = TempDir::new().unwrap();
        let lib_dir = temp.path().join("displaylib");
        fs::create_dir(&lib_dir).unwrap();
        fs::write(
            lib_dir.join("ccpm.toml"),
            "[package]\nname = \"nxdisplaylib\"\nversion = \"0.3.0\"\nlanguage = \"cpp\"\nkind = \"lib\"\n\n\
             [lib]\nsources = [\"source\"]\n",
        )
        .unwrap();

        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nnxdisplaylib = { path = \"displaylib\" }\n",
        );

        let lockfile = resolve(
            &root,
            temp.path(),
            &Target::new("switch").unwrap(),
            &MockPackageBackend::empty(),
        )
        .unwrap();

        assert_eq!(lockfile.packages.len(), 1);
        let locked = &lockfile.packages[0];
        assert_eq!(locked.name, "nxdisplaylib");
        assert_eq!(locked.version, "0.3.0");
        assert_eq!(
            locked.source,
            LockedSource::Path {
                path: "displaylib".into(),
            },
        );
    }

    #[test]
    fn locks_a_git_dependency_without_recursing() {
        let root = manifest(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\nnxdisplaylib = { git = \"https://example.invalid/lib.git\", rev = \"main\" }\n",
        );

        let lockfile = resolve(
            &root,
            Path::new("."),
            &Target::new("switch").unwrap(),
            &MockPackageBackend::empty(),
        )
        .unwrap();

        assert_eq!(lockfile.packages.len(), 1);
        let locked = &lockfile.packages[0];
        assert_eq!(locked.name, "nxdisplaylib");
        assert_eq!(locked.version, "main");
        assert!(matches!(locked.source, LockedSource::Git { .. }));
    }
}

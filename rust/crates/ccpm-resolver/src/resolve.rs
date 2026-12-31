//! Dependency graph resolution.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ccpm_backend::{PackageBackend, PackageMeta, PinnedPackage};
use ccpm_core::{PacmanVersion, PacmanVersionReq, Target};
use ccpm_manifest::{
    Dependency, LOCKFILE_VERSION, LockedPackage, LockedSource, Lockfile, MANIFEST_FILE_NAME,
    Manifest,
};

use crate::error::{Error, LockedPackageUnavailable, Result, StatedRequirement};
use crate::features::{
    ActiveFeatures, FeatureRequest, FeatureRoot, GraphFeatures, activate as activate_features,
};

/// Resolve a manifest's dependency graph into a lockfile, keeping what `held` locks.
///
/// The effective dependencies are `[dependencies]` overlaid with `[targets.<target>.dependencies]`.
/// An optional one is in the graph when the locked activation of `features` turns it on.
/// Registry dependencies are resolved by their full name verbatim, with their transitive dependencies.
/// Each is verified against `package_backend`, with every requirement a manifest states on it.
/// Path dependencies are read recursively from disk, one directory per package name.
/// Git dependencies are locked without their own dependencies, so `ccpm.lock` lists them.
///
/// A registry package `held` records keeps its version and checksum, and a git one its commit.
/// An installed copy of a locked version satisfies the lock, whatever the source serves.
/// The source is asked only for what no installed copy satisfies.
/// A locked version failing a requirement a manifest states is released, and resolved anew.
/// An empty `held` locks nothing.
///
/// # Errors
///
/// A dependency cannot be found or read, or no version meets every requirement on it.
/// A feature is asked of a package that does not have it.
/// [`Error::LockedPackagesUnavailable`] when a needed locked package is not installed nor served.
/// A package nothing needs keeps what `held` records.
pub fn resolve(
    root_manifest: &Manifest,
    root_dir: &Path,
    target: &Target,
    package_backend: &dyn PackageBackend,
    held: &Lockfile,
    features: &GraphFeatures<'_>,
) -> Result<Lockfile> {
    let _span = tracing::info_span!("resolve", target = %target.as_str()).entered();
    let every;
    let locked = match features.locked {
        Some(locked) => locked,
        None => {
            every = every_feature(root_manifest, root_dir, target)?;
            &every
        }
    };
    let mut walker = Walker::new(target, Source::Backend(package_backend), held, locked);
    walker.needed = features.needed;
    let lockfile = walker.walk(root_manifest, root_dir)?;
    tracing::info!(
        packages = lockfile.packages.len(),
        "resolved dependency graph"
    );
    Ok(lockfile)
}

/// What `held` records of the dependency graph of a manifest, without any package source.
///
/// The manifests of path dependencies are read from disk.
/// A registry package `held` does not record is left out.
/// An optional dependency is in the graph when `locked` turns it on.
/// No `locked` activates every feature of the manifest.
///
/// # Errors
///
/// A path dependency cannot be read, or the graph holds a cycle or a name collision.
pub fn resolve_from_lock(
    root_manifest: &Manifest,
    root_dir: &Path,
    target: &Target,
    held: &Lockfile,
    locked: Option<&ActiveFeatures>,
) -> Result<Lockfile> {
    let every;
    let locked = match locked {
        Some(locked) => locked,
        None => {
            every = every_feature(root_manifest, root_dir, target)?;
            &every
        }
    };
    Walker::new(target, Source::Lockfile, held, locked).walk(root_manifest, root_dir)
}

/// The activation of every feature of the manifest in `root_dir`.
fn every_feature(
    root_manifest: &Manifest,
    root_dir: &Path,
    target: &Target,
) -> Result<ActiveFeatures> {
    let root = FeatureRoot {
        directory: root_dir,
        manifest: root_manifest,
    };
    activate_features(&[root], target, &FeatureRequest::all())
}

/// Where a walk reads the registry packages from.
#[derive(Clone, Copy)]
enum Source<'a> {
    /// What the backend serves, held to what the lockfile records.
    Backend(&'a dyn PackageBackend),
    /// What the lockfile records, and nothing else.
    Lockfile,
}

/// Depth-first dependency-graph walker.
struct Walker<'a> {
    target: &'a Target,
    source: Source<'a>,
    /// The lockfile the walk is held to.
    held: &'a Lockfile,
    /// Which optional dependencies the walk follows.
    locked: &'a ActiveFeatures,
    /// The activation of what is going to be built, none requiring every locked package.
    needed: Option<&'a ActiveFeatures>,
    resolved: BTreeMap<String, LockedPackage>,
    /// Each registry package walked or queued.
    reached: BTreeSet<String>,
    /// Each registry package walked, with the version it takes.
    taken: BTreeMap<String, String>,
    /// The locked packages reached and still to settle.
    queued: Vec<QueuedPackage>,
    /// The locked packages nothing can give as recorded.
    unavailable: Vec<LockedPackageUnavailable>,
    /// Each requirement stated on a registry package, as read and as written.
    requirements: BTreeMap<String, Vec<(PacmanVersionReq, StatedRequirement)>>,
    visiting: BTreeSet<String>,
    /// Lowercased package name to the path directory that declares it.
    declared: BTreeMap<String, Declaration>,
}

/// A locked registry package reached by the walk.
///
/// What it takes is settled once every requirement is known.
struct QueuedPackage {
    /// The full package name.
    name: String,
    /// The packages being walked when this one was reached.
    chain: BTreeSet<String>,
}

/// A path directory declaring a package name.
struct Declaration {
    /// The name as the manifest writes it.
    name: String,
    /// The directory as the dependency reaches it.
    directory: PathBuf,
    /// The one spelling of the directory, equal for every path to it.
    identity: PathBuf,
}

impl<'a> Walker<'a> {
    /// A walker that has reached nothing.
    fn new(
        target: &'a Target,
        source: Source<'a>,
        held: &'a Lockfile,
        locked: &'a ActiveFeatures,
    ) -> Self {
        Walker {
            target,
            source,
            held,
            locked,
            needed: None,
            resolved: BTreeMap::new(),
            reached: BTreeSet::new(),
            taken: BTreeMap::new(),
            queued: Vec::new(),
            unavailable: Vec::new(),
            requirements: BTreeMap::new(),
            visiting: BTreeSet::new(),
            declared: BTreeMap::new(),
        }
    }

    /// Walk the graph of `manifest`, then settle what needed every requirement.
    fn walk(mut self, manifest: &Manifest, manifest_dir: &Path) -> Result<Lockfile> {
        // Said once for each resolution against a source, not for each read of the lockfile.
        if matches!(self.source, Source::Backend(_)) {
            for (package, feature) in &self.locked.unfetched {
                tracing::warn!(
                    %package,
                    %feature,
                    "a git dependency is not fetched, the feature asked of it has no effect",
                );
            }
        }
        self.resolve_manifest_dependencies(manifest, manifest_dir)?;
        self.settle_locked()?;
        self.pass_over_unneeded();
        if !self.unavailable.is_empty() {
            self.unavailable
                .sort_by(|left, right| left.package().cmp(right.package()));
            return Err(Error::LockedPackagesUnavailable {
                packages: self.unavailable,
            });
        }
        // The lockfile alone offers nothing a requirement could be checked against.
        if matches!(self.source, Source::Backend(_)) {
            self.check_requirements()?;
        }
        Ok(Lockfile {
            version: LOCKFILE_VERSION,
            packages: self.resolved.into_values().collect(),
        })
    }

    /// Forget the unavailable packages that nothing to be built depends on.
    ///
    /// Their entries stay as the lockfile records them.
    fn pass_over_unneeded(&mut self) {
        let Some(needed) = self.needed else {
            return;
        };
        if self.unavailable.is_empty() {
            return;
        }
        let graph = needed.restrict(&Lockfile {
            version: LOCKFILE_VERSION,
            packages: self.resolved.values().cloned().collect(),
        });
        self.unavailable.retain(|unavailable| {
            let is_needed = graph
                .packages
                .iter()
                .any(|package| package.name == unavailable.package());
            if !is_needed {
                tracing::info!(
                    cause = %unavailable,
                    "a locked package no active feature needs is unavailable, its entry is kept",
                );
            }
            is_needed
        });
    }

    /// Resolve the dependencies of a manifest that the locked activation builds for the target.
    ///
    /// They are its global `[dependencies]` overlaid with the target's overlay.
    fn resolve_manifest_dependencies(
        &mut self,
        manifest: &Manifest,
        manifest_dir: &Path,
    ) -> Result<Vec<String>> {
        let dependencies = self.locked.dependencies_of(manifest, self.target);
        let stated_by = manifest.package.as_ref().map_or_else(
            || manifest_dir.display().to_string(),
            |package| package.name.clone(),
        );
        self.resolve_dependencies(&dependencies, manifest_dir, &stated_by)
    }

    /// Resolve every entry of the `[dependencies]` table `stated_by` declares.
    ///
    /// Returns the sorted names of the direct dependencies.
    fn resolve_dependencies(
        &mut self,
        dependencies: &BTreeMap<String, Dependency>,
        manifest_dir: &Path,
        stated_by: &str,
    ) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for (key, dependency) in dependencies {
            let name = match dependency {
                Dependency::Version(_) | Dependency::Registry(_) => {
                    if let Some(requirement) = dependency.version() {
                        self.require(key, requirement, stated_by)?;
                    }
                    self.resolve_registry(key)?;
                    key.clone()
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

    /// Record the requirement `stated_by` states on a registry package.
    fn require(&mut self, package: &str, requirement: &str, stated_by: &str) -> Result<()> {
        let parsed = PacmanVersionReq::parse(requirement).map_err(|source| {
            Error::InvalidVersionRequirement {
                dependency: package.to_owned(),
                source,
            }
        })?;
        self.requirements
            .entry(package.to_owned())
            .or_default()
            .push((
                parsed,
                StatedRequirement {
                    requirement: requirement.to_owned(),
                    stated_by: stated_by.to_owned(),
                },
            ));
        Ok(())
    }

    /// Refuse a package whose offered version fails a requirement stated on it.
    ///
    /// It runs once the graph is walked, when every requirement is known.
    fn check_requirements(&self) -> Result<()> {
        for (package, requirements) in &self.requirements {
            // A requirement is only recorded on a package the walk then resolves.
            let Some(available) = self.taken.get(package) else {
                continue;
            };
            if !self.meets_requirements(package, available) {
                return Err(Error::VersionUnavailable {
                    dependency: package.clone(),
                    requirements: requirements
                        .iter()
                        .map(|(_, stated)| stated.clone())
                        .collect(),
                    available: available.clone(),
                });
            }
        }
        Ok(())
    }

    /// Resolve a registry dependency by its full package name, verbatim.
    ///
    /// The dependency key is the full real package name.
    /// It is looked up against the package source with no prefixing or truncation.
    /// Its entry replaces one a path or git source of the same name made.
    fn resolve_registry(&mut self, package: &str) -> Result<()> {
        if self.visiting.contains(package) {
            return Err(Error::DependencyCycle {
                package: package.to_owned(),
            });
        }
        if !self.reached.insert(package.to_owned()) {
            return Ok(());
        }

        let locked = self.locked_registry(package);
        match self.source {
            Source::Lockfile => match recorded(package, &locked) {
                Some(meta) => self.take(package, meta),
                None => Ok(()),
            },
            // Whether a lock binds is known once every requirement is.
            Source::Backend(_) if !locked.is_empty() => {
                self.queued.push(QueuedPackage {
                    name: package.to_owned(),
                    chain: self.visiting.clone(),
                });
                Ok(())
            }
            Source::Backend(backend) => self.take(package, offer(backend, package)?),
        }
    }

    /// Record a registry package as `meta` describes it, then walk what it depends on.
    fn take(&mut self, package: &str, meta: PackageMeta) -> Result<()> {
        let mut dependencies = meta.depends;
        dependencies.sort();
        dependencies.dedup();
        tracing::debug!(
            package,
            version = %meta.version,
            dependencies = dependencies.len(),
            "resolved registry package",
        );
        self.follow(package, &dependencies)?;
        self.taken.insert(package.to_owned(), meta.version.clone());
        self.resolved.insert(
            package.to_owned(),
            LockedPackage {
                name: package.to_owned(),
                version: meta.version,
                checksum: meta.checksum,
                dependencies,
                source: LockedSource::Registry {
                    registry: package.to_owned(),
                },
            },
        );
        Ok(())
    }

    /// The registry entries the lockfile records for `package`.
    fn locked_registry(&self, package: &str) -> Vec<&'a LockedPackage> {
        self.held
            .packages
            .iter()
            .filter(|locked| {
                locked.name == package && matches!(locked.source, LockedSource::Registry { .. })
            })
            .collect()
    }

    /// Resolve the registry dependencies of `package`.
    fn follow(&mut self, package: &str, dependencies: &[String]) -> Result<()> {
        self.visiting.insert(package.to_owned());
        for dependency in dependencies {
            self.resolve_registry(dependency)?;
        }
        self.visiting.remove(package);
        Ok(())
    }

    /// Settle each queued package, now that every requirement is known.
    fn settle_locked(&mut self) -> Result<()> {
        // A walk of the lockfile alone queues nothing.
        let Source::Backend(backend) = self.source else {
            return Ok(());
        };
        while let Some(queued) = self.queued.pop() {
            self.visiting = queued.chain;
            self.settle(backend, &queued.name)?;
        }
        Ok(())
    }

    /// Take a locked package from its installed copy or its source, or record why neither gives it.
    ///
    /// Only the locked versions meeting every requirement bind, and without one the lock is released.
    fn settle(&mut self, backend: &dyn PackageBackend, package: &str) -> Result<()> {
        let locked = self.locked_registry(package);
        let binding: Vec<&LockedPackage> = locked
            .iter()
            .copied()
            .filter(|locked| self.meets_requirements(package, &locked.version))
            .collect();
        if binding.is_empty() {
            let meta = offer(backend, package)?;
            tracing::info!(
                package,
                version = %meta.version,
                "the locked version fails the requirements, and is released",
            );
            return self.take(package, meta);
        }

        let installed = backend.installed(package)?;
        if let Some(copy) = &installed
            && let Some(satisfied) = binding.iter().find(|locked| copy.matches(&pinned(locked)))
        {
            return self.take(package, described(satisfied));
        }
        let installed = installed.map(|copy| copy.version);
        let Some(meta) = backend.resolved_meta(package)? else {
            self.unavailable.push(LockedPackageUnavailable::Withdrawn {
                package: package.to_owned(),
                locked: versions(&binding),
                installed,
            });
            return self.keep_locked(package, &binding);
        };
        let same_version: Vec<&LockedPackage> = binding
            .iter()
            .copied()
            .filter(|locked| locked.version == meta.version)
            .collect();
        if same_version.is_empty() {
            self.unavailable
                .push(LockedPackageUnavailable::VersionMoved {
                    package: package.to_owned(),
                    locked: versions(&binding),
                    offered: meta.version,
                    installed,
                });
            return self.keep_locked(package, &binding);
        }
        if let Some((recorded, offered)) = changed_checksum(&same_version, meta.checksum.as_deref())
        {
            self.unavailable
                .push(LockedPackageUnavailable::ChecksumChanged {
                    package: package.to_owned(),
                    version: meta.version.clone(),
                    locked: recorded,
                    offered,
                    installed,
                });
            return self.keep_locked(package, &binding);
        }
        self.take(package, meta)
    }

    /// Record an unavailable package as its first binding entry does.
    fn keep_locked(&mut self, package: &str, binding: &[&LockedPackage]) -> Result<()> {
        match binding.first() {
            Some(first) => self.take(package, described(first)),
            None => Ok(()),
        }
    }

    /// Whether `version` of `package` meets every requirement stated on it.
    fn meets_requirements(&self, package: &str, version: &str) -> bool {
        let version = PacmanVersion::new(version);
        self.requirements.get(package).is_none_or(|requirements| {
            requirements
                .iter()
                .all(|(parsed, _)| parsed.matches(&version))
        })
    }

    /// Resolve a path dependency, reading and recursing into its manifest.
    fn resolve_path(&mut self, key: &str, directory: &Path, path: String) -> Result<String> {
        let manifest_path = directory.join(MANIFEST_FILE_NAME);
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

        if self.declare(&name, directory)? {
            if self.visiting.contains(&name) {
                return Err(Error::DependencyCycle { package: name });
            }
            return Ok(name);
        }

        self.visiting.insert(name.clone());
        let dependencies = self.resolve_manifest_dependencies(&manifest, directory)?;
        self.visiting.remove(&name);

        tracing::debug!(package = %name, version = %version, "resolved path dependency");
        // A registry or git entry of the same name is the locked one.
        self.resolved
            .entry(name.clone())
            .or_insert_with(|| LockedPackage {
                name: name.clone(),
                version,
                checksum: None,
                dependencies,
                source: LockedSource::Path { path: path.into() },
            });
        Ok(name)
    }

    /// Record the path directory declaring a package name, refusing a second one.
    ///
    /// Names differing only by letter case are one name, as their files are on some file systems.
    /// Returns whether this directory already declared the name.
    fn declare(&mut self, name: &str, directory: &Path) -> Result<bool> {
        let identity = fs::canonicalize(directory).map_err(|source| Error::Directory {
            path: directory.to_path_buf(),
            source,
        })?;
        match self.declared.entry(name.to_lowercase()) {
            Entry::Vacant(entry) => {
                entry.insert(Declaration {
                    name: name.to_owned(),
                    directory: directory.to_path_buf(),
                    identity,
                });
                Ok(false)
            }
            Entry::Occupied(entry) if entry.get().identity == identity => Ok(true),
            Entry::Occupied(entry) => Err(Error::PackageNameCollision {
                first_name: entry.get().name.clone(),
                first_directory: entry.get().directory.clone(),
                second_name: name.to_owned(),
                second_directory: directory.to_path_buf(),
            }),
        }
    }

    /// Lock a git dependency without walking its transitive graph.
    ///
    /// Its entry replaces one a path of the same name made, and yields to a registry one.
    fn resolve_git(&mut self, key: &str, git: &str, rev: Option<&str>) -> String {
        let name = key.to_owned();
        let revision = rev.unwrap_or("HEAD").to_owned();
        tracing::debug!(package = %name, git, rev = %revision, "locked git dependency");
        let mut locked = LockedPackage {
            name: name.clone(),
            version: revision.clone(),
            checksum: None,
            dependencies: Vec::new(),
            source: LockedSource::Git {
                git: git.to_owned(),
                rev: revision,
                commit: None,
            },
        };
        // The commit already locked for this repository and revision is kept.
        if let Some(held) = self
            .held
            .packages
            .iter()
            .find(|held| held.is_same_dependency(&locked))
        {
            locked.source = held.source.clone();
        }
        match self.resolved.entry(name.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(locked);
            }
            Entry::Occupied(mut entry)
                if matches!(entry.get().source, LockedSource::Path { .. }) =>
            {
                entry.insert(locked);
            }
            Entry::Occupied(_) => {}
        }
        name
    }
}

/// The exact package a locked entry records.
pub fn pinned(locked: &LockedPackage) -> PinnedPackage {
    PinnedPackage {
        name: locked.name.clone(),
        version: locked.version.clone(),
        checksum: locked.checksum.clone(),
    }
}

/// What the backend offers of a package the lockfile does not bind.
fn offer(backend: &dyn PackageBackend, package: &str) -> Result<PackageMeta> {
    backend
        .resolved_meta(package)?
        .ok_or_else(|| Error::PackageNotFound {
            package: package.to_owned(),
        })
}

/// A locked entry in the words of a package source.
fn described(locked: &LockedPackage) -> PackageMeta {
    PackageMeta {
        name: locked.name.clone(),
        version: locked.version.clone(),
        checksum: locked.checksum.clone(),
        depends: locked.dependencies.clone(),
    }
}

/// What the lockfile records of a registry package, none when it records nothing.
///
/// Several entries of one name give the first version and every dependency.
fn recorded(package: &str, locked: &[&LockedPackage]) -> Option<PackageMeta> {
    let first = locked.first()?;
    Some(PackageMeta {
        name: package.to_owned(),
        depends: dependencies_of(locked),
        ..described(first)
    })
}

/// The versions of locked entries, each once.
fn versions(locked: &[&LockedPackage]) -> Vec<String> {
    let versions: BTreeSet<&str> = locked
        .iter()
        .map(|locked| locked.version.as_str())
        .collect();
    versions.into_iter().map(str::to_owned).collect()
}

/// Every dependency of locked entries, each once.
fn dependencies_of(locked: &[&LockedPackage]) -> Vec<String> {
    let dependencies: BTreeSet<&String> = locked
        .iter()
        .flat_map(|locked| &locked.dependencies)
        .collect();
    dependencies.into_iter().cloned().collect()
}

/// The recorded and the offered checksum of a locked version, when they differ.
///
/// A version recorded or offered without a checksum differs from nothing.
fn changed_checksum(
    same_version: &[&LockedPackage],
    offered: Option<&str>,
) -> Option<(String, String)> {
    let offered = offered?;
    let recorded: Vec<&str> = same_version
        .iter()
        .filter_map(|locked| locked.checksum.as_deref())
        .collect();
    if recorded.contains(&offered) {
        return None;
    }
    recorded
        .first()
        .map(|recorded| ((*recorded).to_owned(), offered.to_owned()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ccpm_backend::{PackageBackend, PackageMeta, PinnedPackage, Result as BackendResult};
    use ccpm_core::BackendKind;
    use tempfile::TempDir;

    use super::*;
    use crate::features::GraphFeatures;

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
        fn installed(&self, _name: &str) -> BackendResult<Option<PinnedPackage>> {
            Ok(None)
        }
        fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
            Ok(())
        }
        fn install(&self, _packages: &[PinnedPackage]) -> BackendResult<()> {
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
            &Lockfile::default(),
            &GraphFeatures::default(),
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
            &Lockfile::default(),
            &GraphFeatures::default(),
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
            &Lockfile::default(),
            &GraphFeatures::default(),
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
            &Lockfile::default(),
            &GraphFeatures::default(),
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
            &Lockfile::default(),
            &GraphFeatures::default(),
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
            &Lockfile::default(),
            &GraphFeatures::default(),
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

    /// Write a library in `root/directory` declaring `name`, with these `[dependencies]` lines.
    fn library(root: &Path, directory: &str, name: &str, dependencies: &str) {
        let directory = root.join(directory);
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("ccpm.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"lib\"\n\n[lib]\n\n[dependencies]\n{dependencies}"
            ),
        )
        .unwrap();
    }

    /// Resolve an application in `root` with these `[dependencies]` lines.
    fn resolve_application(root: &Path, dependencies: &str) -> Result<Lockfile> {
        let application = manifest(&format!(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\n{dependencies}"
        ));
        resolve(
            &application,
            root,
            &Target::new("switch").unwrap(),
            &MockPackageBackend::empty(),
            &Lockfile::default(),
            &GraphFeatures::default(),
        )
    }

    #[test]
    fn refuses_two_directories_whose_names_differ_at_most_by_case() {
        for second in ["gamma", "Gamma"] {
            let temp = TempDir::new().unwrap();
            library(temp.path(), "one", "gamma", "");
            library(temp.path(), "two", second, "");

            let result = resolve_application(
                temp.path(),
                "a = { path = \"one\" }\nb = { path = \"two\" }\n",
            );

            assert!(matches!(
                result,
                Err(Error::PackageNameCollision { first_directory, second_name, .. })
                    if first_directory.ends_with("one") && second_name == second,
            ));
        }
    }

    #[test]
    fn refuses_a_dependency_taking_the_name_of_the_package_that_uses_it() {
        let temp = TempDir::new().unwrap();
        library(
            temp.path(),
            "outer",
            "gamma",
            "g = { path = \"../inner\" }\n",
        );
        library(temp.path(), "inner", "gamma", "");

        let result = resolve_application(temp.path(), "a = { path = \"outer\" }\n");

        assert!(matches!(result, Err(Error::PackageNameCollision { .. })));
    }

    #[test]
    fn walks_a_path_package_whose_name_a_git_dependency_takes() {
        let temp = TempDir::new().unwrap();
        library(
            temp.path(),
            "shared",
            "shared",
            "x = { path = \"../one\" }\n",
        );
        library(temp.path(), "one", "gamma", "");
        library(temp.path(), "two", "gamma", "");

        let result = resolve_application(
            temp.path(),
            "aaa = { path = \"two\" }\n\
             shared = { git = \"https://example.invalid/lib.git\" }\n\
             zzz = { path = \"shared\" }\n",
        );

        assert!(matches!(result, Err(Error::PackageNameCollision { .. })));
    }

    #[test]
    fn accepts_one_directory_reached_by_two_paths() {
        let temp = TempDir::new().unwrap();
        library(temp.path(), "gamma", "gamma", "");

        let lockfile = resolve_application(
            temp.path(),
            "a = { path = \"gamma\" }\nb = { path = \"gamma/../gamma\" }\n",
        )
        .unwrap();

        assert_eq!(lockfile.packages.len(), 1);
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
            &Lockfile::default(),
            &GraphFeatures::default(),
        )
        .unwrap();

        assert_eq!(lockfile.packages.len(), 1);
        let locked = &lockfile.packages[0];
        assert_eq!(locked.name, "nxdisplaylib");
        assert_eq!(locked.version, "main");
        assert!(matches!(locked.source, LockedSource::Git { .. }));
    }

    /// The requirement of `error`, when it is an unmet one.
    fn unmet(result: Result<Lockfile>) -> String {
        match result {
            Err(error @ Error::VersionUnavailable { .. }) => error.to_string(),
            other => panic!("expected an unmet requirement, got {other:?}"),
        }
    }

    /// Resolve an application with these `[dependencies]` against deko3d, which depends on glm.
    fn resolve_against_packages(root: &Path, dependencies: &str) -> Result<Lockfile> {
        let packages = MockPackageBackend::new([
            package("switch-deko3d", &["switch-glm"]),
            package("switch-glm", &[]),
        ]);
        let application = manifest(&format!(
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [dependencies]\n{dependencies}"
        ));
        resolve(
            &application,
            root,
            &Target::new("switch").unwrap(),
            &packages,
            &Lockfile::default(),
            &GraphFeatures::default(),
        )
    }

    #[test]
    fn checks_a_requirement_on_a_package_already_reached() {
        let result = resolve_against_packages(
            Path::new("."),
            "switch-deko3d = {}\nswitch-glm = \">=99\"\n",
        );

        let error = unmet(result);
        assert!(error.contains("\">=99\" from app"), "{error}");
    }

    #[test]
    fn names_both_packages_stating_requirements_no_version_satisfies() {
        let temp = TempDir::new().unwrap();
        library(temp.path(), "one", "one", "switch-glm = \">=1.0\"\n");
        library(temp.path(), "two", "two", "switch-glm = \"<1.0\"\n");

        let result = resolve_against_packages(
            temp.path(),
            "one = { path = \"one\" }\ntwo = { path = \"two\" }\n",
        );

        let error = unmet(result);
        assert!(error.contains("\">=1.0\" from one"), "{error}");
        assert!(error.contains("\"<1.0\" from two"), "{error}");
    }

    #[test]
    fn checks_a_requirement_whatever_source_first_took_the_name() {
        for directory_key in ["aaa", "zzz"] {
            let temp = TempDir::new().unwrap();
            library(temp.path(), "glm", "switch-glm", "");

            let result = resolve_against_packages(
                temp.path(),
                &format!("{directory_key} = {{ path = \"glm\" }}\nswitch-glm = \">=99\"\n"),
            );

            unmet(result);
        }
    }

    #[test]
    fn locks_the_same_entry_whatever_the_order_of_the_sources_of_a_name() {
        for directory_key in ["aaa", "zzz"] {
            let temp = TempDir::new().unwrap();
            library(temp.path(), "glm", "switch-glm", "");

            for dependencies in [
                format!("{directory_key} = {{ path = \"glm\" }}\nswitch-glm = {{}}\n"),
                format!(
                    "{directory_key} = {{ path = \"glm\" }}\n\
                     switch-glm = {{ git = \"https://example.invalid/glm.git\" }}\n"
                ),
            ] {
                let lockfile = resolve_against_packages(temp.path(), &dependencies).unwrap();

                assert_eq!(lockfile.packages.len(), 1);
                assert!(
                    !matches!(lockfile.packages[0].source, LockedSource::Path { .. }),
                    "{dependencies}",
                );
            }
        }
    }
}

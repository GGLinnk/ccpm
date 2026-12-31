//! Turning a request into the features and optional dependencies of every package.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ccpm_core::{Target, package_feature_define};
use ccpm_manifest::{Dependency, FeatureTable, FeatureValue, MANIFEST_FILE_NAME, Manifest};

use crate::error::{Error, Result};
use crate::features::active_features::ActivePackage;
use crate::features::{
    ActivationError, ActiveFeatures, DefinedFeature, FeatureRequest, FeatureRoot, Requester,
};

/// Activate the features `request` asks of the `roots`, and everything they ask in turn.
///
/// Each package takes the union of what its users ask, read from the manifests of path dependencies.
/// A value of the request is applied to the roots that have it, as [`check_request`] describes.
///
/// # Errors
///
/// A path dependency cannot be read, or a feature is asked of a package that does not have it.
/// Features of two packages of the graph give one define, active or not.
pub fn activate(
    roots: &[FeatureRoot<'_>],
    target: &Target,
    request: &FeatureRequest,
) -> Result<ActiveFeatures> {
    let mut activation = Activation::new(target);
    // Every root is known before any dependency of one of them reaches it by name.
    let packages: Vec<Rc<Package>> = roots
        .iter()
        .map(|root| activation.enter(root.directory, root.manifest))
        .collect();
    for (root, package) in roots.iter().zip(&packages) {
        activation.active.reached.insert(package.name.clone());
        activation.require_dependencies(package)?;
        for value in asked_of(root.manifest, &package.table, request) {
            activation.value(package, &value, &Requester::CommandLine)?;
        }
    }
    check_defines(&activation.packages)?;
    Ok(activation.active)
}

/// Refuse features of two packages that sources would see as one.
fn check_defines(packages: &BTreeMap<String, Rc<Package>>) -> Result<()> {
    let mut defined: BTreeMap<String, (&Package, &str)> = BTreeMap::new();
    for package in packages.values() {
        for (feature, _) in package.table.iter() {
            let define = package_feature_define(&package.name, feature);
            let Some((first, first_feature)) = defined.insert(define.clone(), (package, feature))
            else {
                continue;
            };
            // Two packages of one name are refused for that, where the graph is walked.
            if first.name.to_lowercase() == package.name.to_lowercase() {
                continue;
            }
            return Err(ActivationError::SharedDefine {
                define,
                first: Box::new(first.defined(first_feature)),
                second: Box::new(package.defined(feature)),
            }
            .into());
        }
    }
    Ok(())
}

/// Refuse a value of `request` that no root can take.
///
/// A root takes `feature` when it has it.
/// It takes `dependency/feature` when it declares the dependency.
/// It takes `name/feature` when `name` is its own and it has the feature.
///
/// # Errors
///
/// [`ActivationError::UnknownFeatures`], naming every such value.
pub fn check_request(roots: &[FeatureRoot<'_>], request: &FeatureRequest) -> Result<()> {
    let tables: Vec<FeatureTable> = roots
        .iter()
        .map(|root| FeatureTable::of(root.manifest))
        .collect();
    let unknown: Vec<String> = request
        .values
        .iter()
        .filter(|value| {
            !roots
                .iter()
                .zip(&tables)
                .any(|(root, table)| taken_by(root.manifest, table, value).is_some())
        })
        .map(ToString::to_string)
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    Err(ActivationError::UnknownFeatures {
        features: unknown,
        manifests: roots
            .iter()
            .map(|root| root.directory.join(MANIFEST_FILE_NAME))
            .collect(),
    }
    .into())
}

/// The value a root takes of one requested, none when it cannot take it.
fn taken_by(
    manifest: &Manifest,
    table: &FeatureTable,
    requested: &FeatureValue,
) -> Option<FeatureValue> {
    match requested {
        FeatureValue::Feature(feature) => table.contains(feature).then(|| requested.clone()),
        FeatureValue::DependencyFeature {
            dependency,
            feature,
            ..
        } => {
            let declared = manifest
                .declared_dependencies()
                .any(|(name, _)| name == dependency);
            if declared {
                return Some(requested.clone());
            }
            let own = manifest
                .package
                .as_ref()
                .is_some_and(|package| package.name == *dependency);
            (own && table.contains(feature)).then(|| FeatureValue::Feature(feature.clone()))
        }
        // A request never holds `dep:`.
        FeatureValue::Dependency(_) => None,
    }
}

/// Every value `request` asks of one root.
fn asked_of(
    manifest: &Manifest,
    table: &FeatureTable,
    request: &FeatureRequest,
) -> Vec<FeatureValue> {
    let mut asked: Vec<FeatureValue> = request
        .values
        .iter()
        .filter_map(|value| taken_by(manifest, table, value))
        .collect();
    if request.default_features && table.contains(FeatureTable::DEFAULT) {
        asked.push(FeatureValue::Feature(FeatureTable::DEFAULT.to_owned()));
    }
    if request.all_features {
        asked.extend(
            table
                .iter()
                .map(|(name, _)| FeatureValue::Feature(name.to_owned())),
        );
    }
    asked
}

/// A package of the graph, as activation reads it.
struct Package {
    name: String,
    directory: PathBuf,
    table: FeatureTable,
    /// What it declares for the target.
    dependencies: BTreeMap<String, Dependency>,
}

impl Package {
    fn manifest_path(&self) -> PathBuf {
        self.directory.join(MANIFEST_FILE_NAME)
    }

    /// The requester a value written in this package's manifest has.
    fn requester(&self) -> Requester {
        Requester::Manifest(self.manifest_path())
    }

    /// The feature `name` of this package, as an error names it.
    fn defined(&self, name: &str) -> DefinedFeature {
        DefinedFeature {
            package: self.name.clone(),
            feature: name.to_owned(),
            manifest: self.manifest_path(),
        }
    }
}

/// The state of one activation.
struct Activation<'a> {
    target: &'a Target,
    /// Each path package read, under its name.
    packages: BTreeMap<String, Rc<Package>>,
    /// The packages whose required dependencies are followed.
    required: BTreeSet<String>,
    /// The features `name?/feature` holds until something activates the dependency.
    ///
    /// Keyed by package and dependency entry.
    waiting: BTreeMap<(String, String), Vec<(String, Requester)>>,
    active: ActiveFeatures,
}

impl<'a> Activation<'a> {
    fn new(target: &'a Target) -> Self {
        Activation {
            target,
            packages: BTreeMap::new(),
            required: BTreeSet::new(),
            waiting: BTreeMap::new(),
            active: ActiveFeatures::default(),
        }
    }

    /// The package `manifest` in `directory` declares, the first one read under its name.
    fn enter(&mut self, directory: &Path, manifest: &Manifest) -> Rc<Package> {
        let name = manifest
            .package
            .as_ref()
            .map_or_else(String::new, |package| package.name.clone());
        let package = self.packages.entry(name.clone()).or_insert_with(|| {
            Rc::new(Package {
                name: name.clone(),
                directory: directory.to_path_buf(),
                table: FeatureTable::of(manifest),
                dependencies: manifest.dependencies_for(self.target),
            })
        });
        self.active.packages.entry(name).or_default();
        Rc::clone(package)
    }

    /// The package of a path dependency of `from`, declared under `entry`.
    fn read(&mut self, from: &Package, entry: &str, path: &Path) -> Result<Rc<Package>> {
        let directory = from.directory.join(path);
        let manifest_path = directory.join(MANIFEST_FILE_NAME);
        let manifest = Manifest::from_path(&manifest_path)?;
        if manifest.package.is_none() {
            return Err(Error::PathDependencyNotAPackage {
                dependency: entry.to_owned(),
                manifest_path,
            });
        }
        Ok(self.enter(&directory, &manifest))
    }

    /// What is activated of `package`.
    fn of(&mut self, package: &Package) -> &mut ActivePackage {
        self.active
            .packages
            .entry(package.name.clone())
            .or_default()
    }

    /// Follow the dependencies `package` always has, once.
    fn require_dependencies(&mut self, package: &Package) -> Result<()> {
        if !self.required.insert(package.name.clone()) {
            return Ok(());
        }
        for (entry, dependency) in &package.dependencies {
            if !dependency.is_optional() {
                self.follow(package, entry, dependency)?;
            }
        }
        Ok(())
    }

    /// Activate one value written for `package`.
    fn value(
        &mut self,
        package: &Package,
        value: &FeatureValue,
        requester: &Requester,
    ) -> Result<()> {
        match value {
            FeatureValue::Feature(feature) => self.feature(package, feature, requester),
            FeatureValue::Dependency(entry) => self.dependency(package, entry),
            FeatureValue::DependencyFeature {
                dependency,
                feature,
                weak,
            } => self.dependency_feature(package, dependency, feature, *weak, requester),
        }
    }

    /// Activate the feature `name` of `package`, and what it includes.
    fn feature(&mut self, package: &Package, name: &str, requester: &Requester) -> Result<()> {
        let Some(values) = package.table.get(name) else {
            return Err(ActivationError::FeatureNotDeclared {
                requester: requester.clone(),
                package: package.name.clone(),
                feature: name.to_owned(),
                manifest: package.manifest_path(),
            }
            .into());
        };
        if !self.of(package).features.insert(name.to_owned()) {
            return Ok(());
        }
        let own = package.requester();
        for value in values {
            self.value(package, value, &own)?;
        }
        Ok(())
    }

    /// Activate the optional dependency of `package` declared under `entry`.
    ///
    /// An entry the target does not declare, or always has, is left as it is.
    fn dependency(&mut self, package: &Package, entry: &str) -> Result<()> {
        let Some(dependency) = package.dependencies.get(entry) else {
            return Ok(());
        };
        if !dependency.is_optional() || !self.of(package).optional.insert(entry.to_owned()) {
            return Ok(());
        }
        self.follow(package, entry, dependency)?;
        let key = (package.name.clone(), entry.to_owned());
        for (feature, requester) in self.waiting.remove(&key).unwrap_or_default() {
            self.ask(package, entry, dependency, &feature, &requester)?;
        }
        Ok(())
    }

    /// Activate `entry/feature` for `package`, `entry?/feature` when `weak`.
    fn dependency_feature(
        &mut self,
        package: &Package,
        entry: &str,
        feature: &str,
        weak: bool,
        requester: &Requester,
    ) -> Result<()> {
        // A dependency of another target only.
        let Some(dependency) = package.dependencies.get(entry) else {
            return Ok(());
        };
        if dependency.is_optional() {
            if weak && !self.of(package).optional.contains(entry) {
                self.waiting
                    .entry((package.name.clone(), entry.to_owned()))
                    .or_default()
                    .push((feature.to_owned(), requester.clone()));
                return Ok(());
            }
            self.dependency(package, entry)?;
            // Asking a feature of a dependency also turns on the feature named after it.
            if !weak && package.table.contains(entry) {
                self.feature(package, entry, requester)?;
            }
        }
        self.ask(package, entry, dependency, feature, requester)
    }

    /// Reach the package `entry` names, with what the entry asks of it.
    fn follow(&mut self, package: &Package, entry: &str, dependency: &Dependency) -> Result<()> {
        let requester = package.requester();
        let name = match dependency {
            Dependency::Path(path) => {
                let child = self.read(package, entry, &path.path)?;
                self.require_dependencies(&child)?;
                if dependency.uses_default_features() && child.table.contains(FeatureTable::DEFAULT)
                {
                    self.feature(&child, FeatureTable::DEFAULT, &requester)?;
                }
                for feature in dependency.features() {
                    self.feature(&child, feature, &requester)?;
                }
                child.name.clone()
            }
            Dependency::Version(_) | Dependency::Registry(_) => {
                if let Some(feature) = dependency.features().first() {
                    return Err(registry_feature(requester, entry, feature));
                }
                entry.to_owned()
            }
            // Its manifest is not read, so what is asked of it is only noted.
            Dependency::Git(_) => {
                for feature in dependency.features() {
                    self.note_unfetched(entry, feature);
                }
                entry.to_owned()
            }
        };
        self.of(package).children.insert(name.clone());
        self.active.reached.insert(name);
        Ok(())
    }

    /// Ask `feature` of the dependency `package` declares under `entry`.
    fn ask(
        &mut self,
        package: &Package,
        entry: &str,
        dependency: &Dependency,
        feature: &str,
        requester: &Requester,
    ) -> Result<()> {
        match dependency {
            Dependency::Path(path) => {
                let child = self.read(package, entry, &path.path)?;
                self.feature(&child, feature, requester)
            }
            Dependency::Version(_) | Dependency::Registry(_) => {
                Err(registry_feature(requester.clone(), entry, feature))
            }
            Dependency::Git(_) => {
                self.note_unfetched(entry, feature);
                Ok(())
            }
        }
    }

    /// Note a feature asked of a git dependency.
    fn note_unfetched(&mut self, package: &str, feature: &str) {
        self.active
            .unfetched
            .insert((package.to_owned(), feature.to_owned()));
    }
}

/// The refusal of a feature asked of a registry package.
fn registry_feature(requester: Requester, package: &str, feature: &str) -> Error {
    ActivationError::RegistryFeature {
        requester,
        package: package.to_owned(),
        feature: feature.to_owned(),
    }
    .into()
}

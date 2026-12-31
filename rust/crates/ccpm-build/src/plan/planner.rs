//! Turning the packages of a build into the steps of its graph.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ccpm_backend::{AppMetadata, CompileLanguage, CompileUnit, LinkSpec, PackageRequest};
use ccpm_core::{Profile, feature_define, package_feature_define};
use ccpm_manifest::{BuildConfig, Dependency, MergeMode, Package, PathDependency};
use ccpm_workspace::LoadedPackage;

use crate::error::{Error, Result};
use crate::plan::path_graph::{DirectorySpellings, PathDependencies};
use crate::plan::sources::{SourceFile, collect_sources, discover_app_sources};
use crate::plan::{BuildGraph, BuildStep, PlanSettings, StepAction, flags};

/// Adds the packages of one build to a graph whose outputs share one directory.
pub(crate) struct Planner<'a> {
    settings: PlanSettings<'a>,
    /// Toolchain and profile flags applied to every unit (arch, `-O`, `-g`, `-flto`).
    base_flags: Vec<String>,
    /// Defines announcing the target and backend (`CCPM_TARGET_*`, `CCPM_BACKEND_*`).
    ///
    /// Each package adds those of its own active features to them.
    target_backend_defines: Vec<String>,
    spellings: DirectorySpellings,
    graph: BuildGraph,
}

/// The libraries one application links, as planned.
#[derive(Default)]
struct Libraries {
    /// The libraries compiled as part of the application (`merge = "source"`).
    merged: Vec<MergedLibrary>,
    /// Static archives to link, each before the archives of the libraries it depends on.
    archives: Vec<PathBuf>,
    /// Whether a static library holds C++, which requires the C++ link driver.
    needs_cxx_link: bool,
}

/// A library whose sources the application compiles.
struct MergedLibrary {
    /// The library package, whose active features its sources see.
    name: String,
    /// The library's own exports, then those of the packages it depends on.
    include_dirs: Vec<PathBuf>,
    /// The packages whose headers those directories give.
    headers: BTreeSet<String>,
    sources: Vec<SourceFile>,
}

impl<'a> Planner<'a> {
    /// An empty build.
    pub(crate) fn new(settings: PlanSettings<'a>) -> Self {
        let base_flags = flags::arch_and_profile_flags(
            settings.profile,
            settings.profile_config,
            settings.toolchain,
        );
        let target_backend_defines =
            flags::target_backend_defines(settings.target, &settings.backend);
        Planner {
            settings,
            base_flags,
            target_backend_defines,
            spellings: DirectorySpellings::default(),
            graph: BuildGraph::default(),
        }
    }

    /// Name these directories as they are spelled here, wherever a dependency reaches one.
    pub(crate) fn spell_as<'d>(
        &mut self,
        directories: impl Iterator<Item = &'d Path>,
    ) -> Result<()> {
        for directory in directories {
            self.spellings.of(directory).map_err(|source| Error::Io {
                path: directory.to_path_buf(),
                source,
            })?;
        }
        Ok(())
    }

    /// Add a library and those it depends on.
    ///
    /// Returns its static archive, none when its sources are merged into its consumers.
    pub(crate) fn add_library(&mut self, library: &LoadedPackage) -> Result<Option<PathBuf>> {
        let itself = Dependency::Path(PathDependency::new(library.root()));
        let declared = BTreeMap::from([(library.name().to_owned(), itself)]);
        let dependencies = PathDependencies::walk(
            &declared,
            library.root(),
            self.settings.target,
            self.settings.features,
            &mut self.spellings,
        )?;
        self.add_libraries(&dependencies)?;
        let merged = library
            .manifest()
            .lib
            .as_ref()
            .is_some_and(|table| table.merge == MergeMode::Source);
        Ok((!merged).then(|| self.settings.layout.archive_for(library.name())))
    }

    /// Add an application and the libraries it reaches.
    ///
    /// Returns how to package the executable they are linked into.
    pub(crate) fn add_application(
        &mut self,
        application: &LoadedPackage,
    ) -> Result<PackageRequest> {
        let package = application.package();
        let root = application.root();
        let declared = self
            .settings
            .features
            .dependencies_of(application.manifest(), self.settings.target);
        let dependencies = PathDependencies::walk(
            &declared,
            root,
            self.settings.target,
            self.settings.features,
            &mut self.spellings,
        )?;
        let exported = dependencies.include_dirs();
        let exporters = dependencies.exporters();
        let libraries = self.add_libraries(&dependencies)?;
        let own_dirs: Vec<PathBuf> = package
            .build
            .includes
            .iter()
            .map(|dir| root.join(dir))
            .collect();
        let system_dirs = self.settings.toolchain.system_include_dirs();

        let sources = discover_app_sources(&package.build, root)?;
        // Include order: the application's own, then the libraries' exports, then the system's.
        let include_dirs = [own_dirs.as_slice(), &exported, &system_dirs].concat();
        let defines = self.defines_of(&package.name, &package.build, &exporters);
        let mut objects = self.add_compiles(
            &package.name,
            &package.build,
            &defines,
            &sources,
            &include_dirs,
        )?;
        let mut link_with_cxx = libraries.needs_cxx_link || holds_cxx(&sources);
        // A merged library takes the application's settings and searches its own headers first.
        // It reads the application's headers too, when the application has a directory of them.
        for library in libraries.merged {
            let include_dirs = [library.include_dirs.as_slice(), &own_dirs, &system_dirs].concat();
            let mut headers: BTreeSet<&str> = library.headers.iter().map(String::as_str).collect();
            if !own_dirs.is_empty() {
                headers.insert(&package.name);
            }
            let defines = self.defines_of(&library.name, &package.build, &headers);
            objects.extend(self.add_compiles(
                &package.name,
                &package.build,
                &defines,
                &library.sources,
                &include_dirs,
            )?);
            link_with_cxx |= holds_cxx(&library.sources);
        }
        objects.extend(self.add_data(&package.name, &package.build, root)?);

        let executable = self.settings.layout.elf(&package.name);
        // The application's names, then each library's, users before what they depend on.
        // A name repeats for each package declaring it, which keeps every package's own order.
        let mut registry_links = registry_link_names(&declared);
        for &index in &dependencies.link_order {
            registry_links.extend(registry_link_names(&dependencies.packages[index].declared));
        }
        let spec = self.link_spec(
            executable.clone(),
            &registry_links,
            libraries.archives,
            link_with_cxx,
        );
        self.add(&package.name, StepAction::Link { objects, spec })?;

        Ok(PackageRequest {
            executable,
            output_dir: self.settings.layout.profile_dir().to_path_buf(),
            package_name: package.name.clone(),
            metadata: compose_metadata(package),
            icon: package.assets.icon.as_ref().map(|icon| root.join(icon)),
            bundle_dir: package.assets.romfs.as_ref().map(|romfs| root.join(romfs)),
        })
    }

    /// The graph of everything added.
    pub(crate) fn finish(self) -> BuildGraph {
        self.graph
    }

    /// Add the static libraries among the dependencies, and gather what the others merge.
    fn add_libraries(&mut self, dependencies: &PathDependencies) -> Result<Libraries> {
        let mut libraries = Libraries::default();
        for (index, dependency) in dependencies.packages.iter().enumerate() {
            if let Some(library) = &dependency.library
                && library.merge == MergeMode::Source
            {
                libraries.merged.push(MergedLibrary {
                    name: dependency.package.name.clone(),
                    include_dirs: dependencies.include_dirs_for(index),
                    headers: dependencies
                        .exporters_for(index)
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                    sources: collect_sources(&library.sources, &dependency.directory)?,
                });
            }
        }

        for &index in &dependencies.link_order {
            let dependency = &dependencies.packages[index];
            let Some(library) = &dependency.library else {
                continue;
            };
            if library.merge == MergeMode::Source {
                continue;
            }
            let package = &dependency.package;
            let sources = collect_sources(&library.sources, &dependency.directory)?;
            // The consumer's own include directories stay private to the consumer.
            let mut include_dirs = dependencies.include_dirs_for(index);
            include_dirs.extend(self.settings.toolchain.system_include_dirs());
            let headers = dependencies.exporters_for(index);
            let defines = self.defines_of(&package.name, &package.build, &headers);
            let objects = self.add_compiles(
                &package.name,
                &package.build,
                &defines,
                &sources,
                &include_dirs,
            )?;
            let archive = self.settings.layout.archive_for(&package.name);
            self.add(
                &package.name,
                StepAction::Archive {
                    objects,
                    output: archive.clone(),
                },
            )?;
            libraries.needs_cxx_link |= holds_cxx(&sources);
            libraries.archives.push(archive);
        }
        Ok(libraries)
    }

    /// The defines of the sources of `package`, compiled with the settings `build`.
    ///
    /// `headers` names the packages whose headers those sources can include.
    /// The toolchain's and the build's come first, then the target's and the backend's.
    /// Each active feature of `package` follows, under its name alone.
    /// Each active feature of `package` and of `headers` follows, under the names of both,
    /// so a header reads the same in every source that includes it.
    fn defines_of(
        &self,
        package: &str,
        build: &BuildConfig,
        headers: &BTreeSet<&str>,
    ) -> Vec<String> {
        let features = self.settings.features;
        let mut defines = flags::all_defines(build, self.settings.toolchain);
        defines.extend(self.target_backend_defines.iter().cloned());
        defines.extend(features.features_of(package).map(feature_define));
        let mut named = headers.clone();
        named.insert(package);
        for name in named {
            let active = features.features_of(name);
            defines.extend(active.map(|feature| package_feature_define(name, feature)));
        }
        defines
    }

    /// Add the compile of each source of a package, returning the objects.
    ///
    /// Language flags come from the package's own build config.
    fn add_compiles(
        &mut self,
        package_name: &str,
        build: &BuildConfig,
        defines: &[String],
        sources: &[SourceFile],
        include_dirs: &[PathBuf],
    ) -> Result<Vec<PathBuf>> {
        let cxx_flags = flags::cxx_only_flags(build);
        let c_flags = flags::c_only_flags(build);

        let mut objects = Vec::with_capacity(sources.len());
        for source in sources {
            let mut unit_flags = self.base_flags.clone();
            match source.language {
                CompileLanguage::Cpp => unit_flags.extend(cxx_flags.iter().cloned()),
                CompileLanguage::C => unit_flags.extend(c_flags.iter().cloned()),
            }
            let object = self.settings.layout.object_for(package_name, &source.path);
            objects.push(object.clone());
            self.add(
                package_name,
                StepAction::Compile(CompileUnit {
                    source: source.path.clone(),
                    object,
                    language: source.language,
                    include_dirs: include_dirs.to_vec(),
                    defines: defines.to_vec(),
                    flags: unit_flags,
                }),
            )?;
        }
        Ok(objects)
    }

    /// Add the embedding of each raw data file of a package, returning the objects.
    fn add_data(
        &mut self,
        package_name: &str,
        build: &BuildConfig,
        root: &Path,
    ) -> Result<Vec<PathBuf>> {
        let mut objects = Vec::new();
        for data_dir in &build.data {
            for data_file in data_files(&root.join(data_dir))? {
                let object = self.settings.layout.object_for(package_name, &data_file);
                objects.push(object.clone());
                self.add(package_name, StepAction::Embed { data_file, object })?;
            }
        }
        Ok(objects)
    }

    /// The link of an executable against its archives and the registry libraries.
    fn link_spec(
        &self,
        output: PathBuf,
        registry_links: &[String],
        archives: Vec<PathBuf>,
        link_with_cxx: bool,
    ) -> LinkSpec {
        let toolchain = self.settings.toolchain;
        let config = self.settings.profile_config;
        let mut link_flags = toolchain.link_flags();
        link_flags.push(format!(
            "-Wl,-Map,{}",
            output.with_extension("map").display()
        ));
        if config
            .strip
            .unwrap_or(matches!(self.settings.profile, Profile::Release))
        {
            link_flags.push("-s".to_owned());
        }
        // Link-time optimization must be passed at link as well as compile.
        if config.lto.unwrap_or(false) {
            link_flags.push("-flto".to_owned());
        }
        LinkSpec {
            output,
            library_dirs: toolchain.system_library_dirs(),
            libraries: flags::link_libraries(registry_links, toolchain),
            archives,
            flags: link_flags,
            link_with_cxx,
        }
    }

    /// Add one step of a package to the graph.
    fn add(&mut self, package: &str, action: StepAction) -> Result<()> {
        self.graph.add(BuildStep {
            package: package.to_owned(),
            action,
        })
    }
}

/// Whether any of the sources is C++.
fn holds_cxx(sources: &[SourceFile]) -> bool {
    sources
        .iter()
        .any(|source| source.language == CompileLanguage::Cpp)
}

/// The files directly inside a data directory, in the order of their paths.
fn data_files(directory: &Path) -> Result<Vec<PathBuf>> {
    if !directory.is_dir() {
        return Err(Error::MissingInputDir {
            path: directory.to_path_buf(),
        });
    }
    let unreadable = |source| Error::Io {
        path: directory.to_path_buf(),
        source,
    };
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Resolve the application metadata, defaulting each field to the package's.
fn compose_metadata(package: &Package) -> AppMetadata {
    let nacp = package.nacp.as_ref();
    AppMetadata {
        title: nacp
            .and_then(|nacp| nacp.title.clone())
            .unwrap_or_else(|| package.name.clone()),
        author: nacp
            .and_then(|nacp| nacp.author.clone())
            .or_else(|| package.authors.first().cloned())
            .unwrap_or_else(|| package.name.clone()),
        version: nacp
            .and_then(|nacp| nacp.version.as_ref().map(ToString::to_string))
            .unwrap_or_else(|| package.version.to_string()),
    }
}

/// The linker library names of the registry dependencies one manifest declares.
///
/// Each uses its explicit `links` name when declared, falling back to the full
/// package name. A package whose name differs from its library (devkitPro's
/// `switch-deko3d` links as `-ldeko3d`) must declare `links`.
fn registry_link_names(dependencies: &BTreeMap<String, Dependency>) -> Vec<String> {
    dependencies
        .iter()
        .filter(|(_, dependency)| dependency.is_registry())
        .map(|(name, dependency)| dependency.links().unwrap_or(name).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ccpm_core::{BackendKind, Target};
    use ccpm_manifest::ProfileConfig;
    use ccpm_resolver::ActiveFeatures;
    use tempfile::TempDir;

    use super::*;
    use crate::plan::BuildLayout;
    use crate::plan::stub_toolchain::StubToolchain;

    /// Write a package in `root/directory`, with one C source.
    fn package(root: &Path, directory: &str, kind: &str, tables: &str) {
        let directory_path = root.join(directory);
        fs::create_dir_all(directory_path.join("source")).unwrap();
        fs::write(
            directory_path.join("ccpm.toml"),
            format!(
                "[package]\nname = \"{directory}\"\nversion = \"0.1.0\"\nlanguage = \"c\"\n\
                 kind = \"{kind}\"\n{tables}"
            ),
        )
        .unwrap();
        fs::write(directory_path.join("source").join("unit.c"), "").unwrap();
    }

    /// Two applications, `one` and `two`, that use one library.
    fn two_applications() -> TempDir {
        let root = TempDir::new().unwrap();
        package(
            root.path(),
            "shared",
            "lib",
            "\n[lib]\nsources = [\"source\"]\n",
        );
        for application in ["one", "two"] {
            package(
                root.path(),
                application,
                "app",
                "\n[package.build]\nsources = [\"source\"]\n\n\
                 [dependencies]\nshared = { path = \"../shared\" }\n",
            );
        }
        root
    }

    /// Plan the applications in the given directories of `root` into one layout of `root`.
    fn plan(root: &Path, applications: &[&str]) -> BuildGraph {
        let target = Target::new("switch").unwrap();
        let layout = BuildLayout::new(root, &target, Profile::Dev);
        let profile_config = ProfileConfig::default();
        let features = ActiveFeatures::default();
        let mut planner = Planner::new(PlanSettings {
            target: &target,
            profile: Profile::Dev,
            profile_config: &profile_config,
            toolchain: &StubToolchain,
            backend: BackendKind::native(),
            layout: &layout,
            features: &features,
        });
        for application in applications {
            let loaded = LoadedPackage::discover(&root.join(application)).unwrap();
            planner.add_application(&loaded).unwrap();
        }
        planner.finish()
    }

    /// How many steps of the graph make a file of this kind for this package.
    fn count(graph: &BuildGraph, package: &str, kind: fn(&StepAction) -> bool) -> usize {
        graph
            .steps()
            .iter()
            .filter(|step| step.package == package && kind(&step.action))
            .count()
    }

    #[test]
    fn planning_writes_nothing() {
        let root = two_applications();

        let graph = plan(root.path(), &["one"]);

        assert!(!graph.steps().is_empty());
        assert!(!root.path().join("target").exists());
        assert!(!root.path().join("one").join("target").exists());
    }

    #[test]
    fn two_applications_share_the_steps_of_a_library_and_no_output() {
        let root = two_applications();

        let graph = plan(root.path(), &["one", "two"]);

        let compile = |action: &StepAction| matches!(action, StepAction::Compile(_));
        let link = |action: &StepAction| matches!(action, StepAction::Link { .. });
        assert_eq!(count(&graph, "shared", compile), 1);
        assert_eq!(graph.steps().len(), 6);
        for application in ["one", "two"] {
            assert_eq!(count(&graph, application, compile), 1);
            assert_eq!(count(&graph, application, link), 1);
        }
        // Each executable needs the archive of the library and its own object.
        for (index, step) in graph.steps().iter().enumerate() {
            if link(&step.action) {
                assert_eq!(graph.needs(index).count(), 2);
            }
        }
    }
}

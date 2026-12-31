//! Resolving library dependencies into linkable build inputs.
//!
//! The cargo model: each library dependency is its own package, compiled into
//! a static archive in the dependency cache and linked into the consumer. A
//! library may opt into `merge = "source"` to be compiled inline instead.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ccpm_backend::CompileLanguage;
use ccpm_core::Target;
use ccpm_manifest::{BuildConfig, Dependency, Manifest, MergeMode};

use crate::compile::{CompileSettings, compile_package};
use crate::error::{Error, Result};
use crate::layout::BuildLayout;
use crate::sources::{SourceFile, collect_sources};

/// The linkable inputs contributed by a consumer's library dependencies.
#[derive(Debug, Default)]
pub(crate) struct LibraryBuild {
    /// Sources merged directly into the consumer (`merge = "source"`).
    pub merged_sources: Vec<SourceFile>,
    /// Built static archives to link, ordered consumer-before-dependency.
    pub archives: Vec<PathBuf>,
    /// Include directories every library dependency exports to the consumer.
    pub include_dirs: Vec<PathBuf>,
    /// How many dependency translation units were (re)compiled this run.
    pub compiled: usize,
    /// How many dependency translation units were already up to date.
    pub up_to_date: usize,
    /// Whether any linked static library is C++, forcing the C++ link driver.
    pub needs_cxx_link: bool,
}

/// A static library dependency recorded for compilation in dependency order.
struct StaticLibrary {
    /// The package's full real name; the archive is `lib<name>.a`.
    name: String,
    /// The package's build config, supplying its compile flags.
    build: BuildConfig,
    /// The library's sources, resolved against its directory.
    sources: Vec<SourceFile>,
}

/// Build every library dependency of a consumer manifest for `target`.
///
/// Static libraries are compiled into archives in the dependency cache;
/// `merge = "source"` libraries have their sources returned for inline
/// compilation. Include directories every library exports are gathered for the
/// consumer's own compile.
pub(crate) fn build_dependencies(
    manifest: &Manifest,
    manifest_dir: &Path,
    target: &Target,
    settings: &CompileSettings<'_>,
    layout: &BuildLayout,
) -> Result<LibraryBuild> {
    let mut out = LibraryBuild::default();
    let mut visited = BTreeSet::new();
    let mut static_libraries = Vec::new();
    discover(
        manifest,
        manifest_dir,
        target,
        &mut out,
        &mut visited,
        &mut static_libraries,
    )?;
    dedup_in_place(&mut out.include_dirs);

    // A library sees the system headers and every library's exported headers,
    // but never the consumer's own includes.
    let mut include_dirs = settings.toolchain.system_include_dirs();
    include_dirs.extend(out.include_dirs.iter().cloned());

    for library in &static_libraries {
        let archive = layout.archive_for(&library.name);
        // A dependency rebuilds on its own source staleness, not on the
        // consumer's flag changes, so it is never force-compiled here.
        let compiled = compile_package(
            &library.sources,
            &library.build,
            &include_dirs,
            settings,
            false,
            layout,
        )?;
        out.compiled += compiled.compiled;
        out.up_to_date += library.sources.len() - compiled.compiled;
        if library
            .sources
            .iter()
            .any(|source| source.language == CompileLanguage::Cpp)
        {
            out.needs_cxx_link = true;
        }
        if compiled.compiled > 0 || !archive.exists() {
            create_dir(&layout.deps_dir())?;
            settings
                .build_backend
                .archive(&compiled.objects, &archive)?;
        }
        out.archives.push(archive);
    }
    Ok(out)
}

/// Walk the path-dependency tree in pre-order, recording each library's
/// exported includes and either its sources (merge) or a build entry (static).
fn discover(
    manifest: &Manifest,
    manifest_dir: &Path,
    target: &Target,
    out: &mut LibraryBuild,
    visited: &mut BTreeSet<String>,
    static_libraries: &mut Vec<StaticLibrary>,
) -> Result<()> {
    for dependency in manifest.dependencies_for(target).values() {
        let Dependency::Path(path_dependency) = dependency else {
            continue;
        };
        let dep_dir = manifest_dir.join(&path_dependency.path);
        let dep_manifest = Manifest::from_path(dep_dir.join("ccpm.toml"))?;
        let package =
            dep_manifest
                .package
                .as_ref()
                .ok_or_else(|| Error::DependencyNotAPackage {
                    path: dep_dir.clone(),
                })?;
        // Pre-order dedup keeps the consumer ahead of its dependencies, the
        // order a left-to-right linker needs.
        if !visited.insert(package.name.clone()) {
            continue;
        }

        if let Some(library) = &dep_manifest.lib {
            for include in &library.includes {
                out.include_dirs.push(dep_dir.join(include));
            }
            match library.merge {
                MergeMode::Source => {
                    out.merged_sources
                        .extend(collect_sources(&library.sources, &dep_dir)?);
                }
                MergeMode::Static => {
                    static_libraries.push(StaticLibrary {
                        name: package.name.clone(),
                        build: package.build.clone(),
                        sources: collect_sources(&library.sources, &dep_dir)?,
                    });
                }
            }
        }

        discover(
            &dep_manifest,
            &dep_dir,
            target,
            out,
            visited,
            static_libraries,
        )?;
    }
    Ok(())
}

/// Remove duplicate paths while preserving first-seen order.
fn dedup_in_place(paths: &mut Vec<PathBuf>) {
    let mut seen = BTreeSet::new();
    paths.retain(|path| seen.insert(path.clone()));
}

/// Create a directory and every missing parent.
fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

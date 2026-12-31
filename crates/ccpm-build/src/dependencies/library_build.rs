//! Building the libraries among a consumer's path dependencies.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ccpm_backend::CompileLanguage;
use ccpm_core::Target;
use ccpm_manifest::{Manifest, MergeMode};

use crate::compile::{CompileSettings, compile_package};
use crate::dependencies::path_graph::{PathGraph, PathPackage};
use crate::error::Result;
use crate::layout::{BuildLayout, create_dir};
use crate::sources::{SourceFile, collect_sources};

/// The linkable inputs contributed by a consumer's library dependencies.
#[derive(Debug, Default)]
pub(crate) struct LibraryBuild {
    /// Sources merged into the consumer (`merge = "source"`).
    pub merged_sources: Vec<SourceFile>,
    /// Static archives to link, each before the archives of the libraries it depends on.
    pub archives: Vec<PathBuf>,
    /// Include directories the libraries export to the consumer.
    pub include_dirs: Vec<PathBuf>,
    /// How many dependency translation units were compiled by this run.
    pub compiled: usize,
    /// How many dependency translation units were already up to date.
    pub up_to_date: usize,
    /// Whether a linked static library holds C++, which requires the C++ link driver.
    pub needs_cxx_link: bool,
}

/// Build every library dependency of a consumer manifest for `target`.
///
/// A static library is compiled and archived under the profile's `deps` directory.
/// A `merge = "source"` library has its sources returned for the consumer to compile.
pub(crate) fn build_dependencies(
    manifest: &Manifest,
    manifest_dir: &Path,
    target: &Target,
    settings: &CompileSettings<'_>,
    layout: &BuildLayout,
) -> Result<LibraryBuild> {
    let dependencies = PathGraph::walk(manifest, manifest_dir, target)?;
    let mut build = LibraryBuild {
        include_dirs: exported_include_dirs(&dependencies.packages),
        ..LibraryBuild::default()
    };

    // A library sees the system headers and every library's exported headers.
    // The consumer's own include directories stay private to the consumer.
    let mut include_dirs = settings.toolchain.system_include_dirs();
    include_dirs.extend(build.include_dirs.iter().cloned());

    for package in &dependencies.packages {
        if let Some(library) = &package.library
            && library.merge == MergeMode::Source
        {
            let sources = collect_sources(&library.sources, &package.directory)?;
            build.merged_sources.extend(sources);
        }
    }

    for &index in &dependencies.link_order {
        let package = &dependencies.packages[index];
        let Some(library) = &package.library else {
            continue;
        };
        if library.merge == MergeMode::Source {
            continue;
        }
        let sources = collect_sources(&library.sources, &package.directory)?;
        let archive = layout.archive_for(&package.package.name);
        // A library recompiles on its own source staleness alone, so it is never forced.
        let compiled = compile_package(
            &sources,
            &package.package.build,
            &include_dirs,
            settings,
            false,
            layout,
        )?;
        build.compiled += compiled.compiled;
        build.up_to_date += sources.len() - compiled.compiled;
        build.needs_cxx_link |= sources
            .iter()
            .any(|source| source.language == CompileLanguage::Cpp);
        if compiled.compiled > 0 || !archive.exists() {
            create_dir(&layout.deps_dir())?;
            settings
                .build_backend
                .archive(&compiled.objects, &archive)?;
        }
        build.archives.push(archive);
    }
    Ok(build)
}

/// The include directories the packages' libraries export, without repeats.
fn exported_include_dirs(packages: &[PathPackage]) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    packages
        .iter()
        .filter_map(|package| package.library.as_ref().map(|library| (package, library)))
        .flat_map(|(package, library)| {
            library
                .includes
                .iter()
                .map(|include| package.directory.join(include))
        })
        .filter(|include| seen.insert(include.clone()))
        .collect()
}

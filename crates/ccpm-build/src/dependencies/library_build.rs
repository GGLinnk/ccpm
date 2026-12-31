//! Building the libraries among a consumer's path dependencies.

use std::path::{Path, PathBuf};

use ccpm_backend::CompileLanguage;
use ccpm_core::Target;
use ccpm_manifest::{Manifest, MergeMode};

use crate::compile::{CompileSettings, compile_package};
use crate::dependencies::path_graph::PathGraph;
use crate::error::Result;
use crate::fingerprint;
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
    /// Whether this run wrote any archive.
    pub archives_rebuilt: bool,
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
    for shadowed in &dependencies.shadowed {
        let built = &dependencies.packages[shadowed.built];
        tracing::warn!(
            package = %built.package.name,
            built = %built.directory.display(),
            ignored = %shadowed.directory.display(),
            "one package name is declared by two directories, only the first is built",
        );
    }
    let mut build = LibraryBuild {
        include_dirs: dependencies.include_dirs(),
        ..LibraryBuild::default()
    };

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
        // The consumer's own include directories stay private to the consumer.
        let mut include_dirs = dependencies.include_dirs_for(index);
        include_dirs.extend(settings.toolchain.system_include_dirs());
        let compiled = compile_package(
            &package.package.name,
            &sources,
            &package.package.build,
            &include_dirs,
            settings,
            &layout.dependency_object_dir(&package.package.name),
        )?;
        build.compiled += compiled.compiled;
        build.up_to_date += compiled.up_to_date;
        build.needs_cxx_link |= sources
            .iter()
            .any(|source| source.language == CompileLanguage::Cpp);
        let members = format!("{:?}", compiled.objects);
        let members_record = archive.with_extension("members");
        if compiled.compiled > 0
            || fingerprint::output_is_stale(&archive, &compiled.objects, &members_record, &members)
        {
            create_dir(&layout.deps_dir())?;
            tracing::info!(
                package = %package.package.name,
                archive = %archive.display(),
                objects = compiled.objects.len(),
                "archiving",
            );
            settings
                .build_backend
                .archive(&compiled.objects, &archive)?;
            fingerprint::write(&members_record, &members)?;
            build.archives_rebuilt = true;
        }
        build.archives.push(archive);
    }
    Ok(build)
}

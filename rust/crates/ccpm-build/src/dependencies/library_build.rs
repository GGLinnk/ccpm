//! Building the libraries among a consumer's path dependencies.

use std::path::{Path, PathBuf};

use ccpm_backend::CompileLanguage;
use ccpm_core::Target;
use ccpm_manifest::{Manifest, MergeMode};

use crate::compile::sources::{SourceFile, collect_sources};
use crate::compile::{CompileSettings, compile_package};
use crate::dependencies::path_graph::PathDependencies;
use crate::error::{Error, Result};
use crate::fingerprint;
use crate::layout::{BuildLayout, create_dir};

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
    /// The units that did not compile, whose libraries are not archived.
    pub failures: Vec<Error>,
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
    let graph = PathDependencies::walk(manifest, manifest_dir, target)?;
    let mut build = LibraryBuild {
        include_dirs: graph.include_dirs(),
        ..LibraryBuild::default()
    };

    for dependency in &graph.packages {
        if let Some(library) = &dependency.library
            && library.merge == MergeMode::Source
        {
            let sources = collect_sources(&library.sources, &dependency.directory)?;
            build.merged_sources.extend(sources);
        }
    }

    for &index in &graph.link_order {
        let dependency = &graph.packages[index];
        let Some(library) = &dependency.library else {
            continue;
        };
        if library.merge == MergeMode::Source {
            continue;
        }
        let package = &dependency.package;
        let sources = collect_sources(&library.sources, &dependency.directory)?;
        let archive = layout.archive_for(&package.name);
        // The consumer's own include directories stay private to the consumer.
        let mut include_dirs = graph.include_dirs_for(index);
        include_dirs.extend(settings.toolchain.system_include_dirs());
        let compiled = compile_package(
            &package.name,
            &sources,
            &package.build,
            &include_dirs,
            settings,
            &layout.dependency_object_dir(&package.name),
        )?;
        build.compiled += compiled.compiled;
        build.up_to_date += compiled.up_to_date;
        // The other libraries still compile, so one build reports every broken unit.
        if !compiled.failures.is_empty() {
            build.failures.extend(compiled.failures);
            continue;
        }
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
                package = %package.name,
                archive = %archive.display(),
                objects = compiled.objects.len(),
                "archiving",
            );
            fingerprint::make_recorded(&members_record, &members, || {
                settings
                    .build_backend
                    .archive(&compiled.objects, &archive)?;
                Ok(())
            })?;
            build.archives_rebuilt = true;
        }
        build.archives.push(archive);
    }
    Ok(build)
}

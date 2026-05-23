//! Source discovery, including source-merged library dependencies.

use std::fs;
use std::path::{Path, PathBuf};

use ccpm_backend::CompileLanguage;
use ccpm_core::Target;
use ccpm_manifest::{BuildConfig, Dependency, Manifest, MergeMode};

use crate::error::{Error, Result};

/// A discovered source file and its compile language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceFile {
    /// The source file path.
    pub path: PathBuf,
    /// The language the file is compiled as.
    pub language: CompileLanguage,
}

/// Build inputs contributed by source-merged library dependencies.
#[derive(Debug, Default)]
pub(crate) struct MergedInputs {
    /// Sources to compile into the consumer.
    pub sources: Vec<SourceFile>,
    /// Include directories exported by the libraries.
    pub include_dirs: Vec<PathBuf>,
}

/// Classify a file by extension, or `None` when it is not a compilable source.
fn classify(path: &Path) -> Option<CompileLanguage> {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("cpp" | "cc" | "cxx") => Some(CompileLanguage::Cpp),
        Some("c") => Some(CompileLanguage::C),
        _ => None,
    }
}

/// Recursively collect compilable sources beneath a directory.
fn collect_into(dir: &Path, sources: &mut Vec<SourceFile>) -> Result<()> {
    let entries = fs::read_dir(dir).map_err(|source| Error::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        if file_type.is_dir() {
            collect_into(&path, sources)?;
        } else if let Some(language) = classify(&path) {
            sources.push(SourceFile { path, language });
        }
    }
    Ok(())
}

/// Collect sources from each listed directory, resolved against `base`.
fn collect_sources(dirs: &[PathBuf], base: &Path) -> Result<Vec<SourceFile>> {
    let mut sources = Vec::new();
    for dir in dirs {
        let resolved = base.join(dir);
        if !resolved.is_dir() {
            return Err(Error::MissingInputDir { path: resolved });
        }
        collect_into(&resolved, &mut sources)?;
    }
    sources.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(sources)
}

/// Discover the application's own sources.
pub(crate) fn discover_app_sources(build: &BuildConfig, app_dir: &Path) -> Result<Vec<SourceFile>> {
    collect_sources(&build.sources, app_dir)
}

/// Collect the sources and include directories of every source-merged path
/// library dependency, transitively.
///
/// Dependencies are taken for the build target, so a target's dependency
/// overlay contributes its source-merged path libraries too.
pub(crate) fn merged_libraries(
    manifest: &Manifest,
    manifest_dir: &Path,
    target: &Target,
) -> Result<MergedInputs> {
    let mut merged = MergedInputs::default();
    for dependency in manifest.dependencies_for(target).values() {
        let Dependency::Path(path_dep) = dependency else {
            continue;
        };
        let dep_dir = manifest_dir.join(&path_dep.path);
        let dep_manifest = Manifest::from_path(dep_dir.join("ccpm.toml"))?;

        if let Some(library) = &dep_manifest.lib
            && library.merge == MergeMode::Source
        {
            merged
                .sources
                .extend(collect_sources(&library.sources, &dep_dir)?);
            merged
                .include_dirs
                .extend(library.includes.iter().map(|include| dep_dir.join(include)));
        }

        let nested = merged_libraries(&dep_manifest, &dep_dir, target)?;
        merged.sources.extend(nested.sources);
        merged.include_dirs.extend(nested.include_dirs);
    }
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn discovers_sources_recursively_and_classifies_by_extension() {
        let temp = TempDir::new().unwrap();
        let nested = temp.path().join("source").join("gfx");
        fs::create_dir_all(&nested).unwrap();
        fs::write(temp.path().join("source").join("main.cpp"), "").unwrap();
        fs::write(nested.join("draw.c"), "").unwrap();
        fs::write(temp.path().join("source").join("notes.txt"), "").unwrap();

        let build = BuildConfig {
            sources: vec!["source".into()],
            ..BuildConfig::default()
        };
        let sources = discover_app_sources(&build, temp.path()).unwrap();

        assert_eq!(sources.len(), 2);
        assert!(
            sources
                .iter()
                .any(|file| file.language == CompileLanguage::Cpp)
        );
        assert!(
            sources
                .iter()
                .any(|file| file.language == CompileLanguage::C)
        );
    }

    #[test]
    fn reports_a_missing_source_directory() {
        let temp = TempDir::new().unwrap();
        let build = BuildConfig {
            sources: vec!["absent".into()],
            ..BuildConfig::default()
        };
        assert!(matches!(
            discover_app_sources(&build, temp.path()),
            Err(Error::MissingInputDir { .. }),
        ));
    }
}

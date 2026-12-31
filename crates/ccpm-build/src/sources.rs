//! Source discovery for an application and its source-merged libraries.

use std::fs;
use std::path::{Path, PathBuf};

use ccpm_backend::CompileLanguage;
use ccpm_manifest::BuildConfig;

use crate::error::{Error, Result};

/// A discovered source file and its compile language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceFile {
    /// The source file path.
    pub path: PathBuf,
    /// The language the file is compiled as.
    pub language: CompileLanguage,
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
pub(crate) fn collect_sources(dirs: &[PathBuf], base: &Path) -> Result<Vec<SourceFile>> {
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

//! The diagnostics kept beside the output of a step, to repeat them while that output is current.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use ccpm_backend::Diagnostic;

use crate::error::{Error, Result};

/// The path of the file keeping the diagnostics of the step that made `output`.
fn diagnostics_path(output: &Path) -> PathBuf {
    // As short as the object's own extension, so a long source path gains no length.
    output.with_extension("w")
}

/// Keep what the tools reported while making `output`, and nothing from an earlier run.
///
/// # Errors
///
/// [`Error::Io`] when the file cannot be written or removed.
pub(super) fn keep(output: &Path, diagnostics: &[Diagnostic]) -> Result<()> {
    let path = diagnostics_path(output);
    let kept = if diagnostics.is_empty() {
        match fs::remove_file(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            removed => removed,
        }
    } else {
        serde_json::to_vec(diagnostics)
            .map_err(std::io::Error::from)
            .and_then(|text| fs::write(&path, text))
    };
    kept.map_err(|source| Error::Io { path, source })
}

/// What the tools reported while making `output`.
///
/// A file that cannot be read is logged, and its diagnostics are not repeated.
pub(super) fn kept(output: &Path) -> Vec<Diagnostic> {
    let path = diagnostics_path(output);
    let read = match fs::read(&path) {
        Ok(text) => serde_json::from_slice(&text).map_err(std::io::Error::from),
        Err(error) if error.kind() == ErrorKind::NotFound => return Vec::new(),
        Err(error) => Err(error),
    };
    read.unwrap_or_else(|error| {
        tracing::warn!(path = %path.display(), %error, "unreadable diagnostics of an earlier run");
        Vec::new()
    })
}

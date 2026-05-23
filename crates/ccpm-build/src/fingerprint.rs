//! Incremental-build staleness checks.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use crate::error::{Error, Result};

/// The last modification time of a path, if it can be read.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// The prerequisite paths listed in a compiler-emitted `.d` depfile.
fn depfile_prerequisites(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .filter(|token| *token != "\\" && !token.ends_with(':'))
        .collect()
}

/// Read the stored compile-flag fingerprint, if one exists.
pub(crate) fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// Store the compile-flag fingerprint.
pub(crate) fn write(path: &Path, fingerprint: &str) -> Result<()> {
    fs::write(path, fingerprint).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Whether an object must be recompiled because it is missing or older than
/// its source or any header recorded in its depfile.
pub(crate) fn is_stale(source: &Path, object: &Path) -> bool {
    let Some(object_time) = modified(object) else {
        return true;
    };
    if modified(source).is_none_or(|time| time > object_time) {
        return true;
    }
    let depfile = object.with_extension("d");
    if let Ok(text) = fs::read_to_string(&depfile) {
        for prerequisite in depfile_prerequisites(&text) {
            if modified(Path::new(prerequisite)).is_some_and(|time| time > object_time) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_prerequisites_dropping_targets_and_continuations() {
        let depfile = "obj/main.o: source/main.cpp \\\n  include/app.h\ninclude/app.h:\n";
        let prerequisites = depfile_prerequisites(depfile);
        assert_eq!(prerequisites, ["source/main.cpp", "include/app.h"]);
    }

    #[test]
    fn a_missing_object_is_always_stale() {
        assert!(is_stale(
            Path::new("source/main.cpp"),
            Path::new("obj/does-not-exist.o"),
        ));
    }
}

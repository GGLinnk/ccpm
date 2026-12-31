//! Incremental-build staleness checks.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ccpm_backend::CompileUnit;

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

/// Read a stored record, if one exists.
pub(crate) fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// Store a record.
pub(crate) fn write(path: &Path, record: &str) -> Result<()> {
    fs::write(path, record).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Whether a unit must be compiled.
///
/// Its object is outdated, or was built from other inputs than the unit carries.
pub(crate) fn unit_is_stale(unit: &CompileUnit) -> bool {
    is_stale(&unit.source, &unit.object)
        || read(&unit_record_path(&unit.object)).as_deref() != Some(unit_inputs(unit).as_str())
}

/// The path of the record of the inputs that built an object.
pub(crate) fn unit_record_path(object: &Path) -> PathBuf {
    // As short as the object's own extension, so a long source path gains no length.
    object.with_extension("u")
}

/// The record text of a unit, covering every field handed to the compiler.
pub(crate) fn unit_inputs(unit: &CompileUnit) -> String {
    format!("{unit:?}")
}

/// Whether an output made from several files must be made again.
///
/// It is missing, was recorded with other inputs than `record`, or is older than one of `input_files`.
pub(crate) fn output_is_stale(
    output: &Path,
    input_files: &[PathBuf],
    record_path: &Path,
    record: &str,
) -> bool {
    let Some(output_time) = modified(output) else {
        return true;
    };
    read(record_path).as_deref() != Some(record)
        || input_files
            .iter()
            .any(|input| modified(input).is_none_or(|time| time > output_time))
}

/// Whether an object is missing or older than its source or a header in its depfile.
fn is_stale(source: &Path, object: &Path) -> bool {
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
    use tempfile::TempDir;

    use super::*;

    /// Date an existing file.
    fn set_modified(path: &Path, time: SystemTime) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn an_output_is_stale_on_other_inputs_or_a_newer_input_file() {
        let temp = TempDir::new().unwrap();
        let input = temp.path().join("input.o");
        let output = temp.path().join("libfoo.a");
        let record = temp.path().join("libfoo.members");
        let inputs = [input.clone()];
        assert!(output_is_stale(&output, &inputs, &record, "members"));

        fs::write(&input, "").unwrap();
        fs::write(&output, "").unwrap();
        write(&record, "members").unwrap();
        set_modified(&input, SystemTime::UNIX_EPOCH);
        assert!(!output_is_stale(&output, &inputs, &record, "members"));
        assert!(output_is_stale(&output, &inputs, &record, "other members"));

        set_modified(&output, SystemTime::UNIX_EPOCH);
        set_modified(&input, SystemTime::now());
        assert!(output_is_stale(&output, &inputs, &record, "members"));
    }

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

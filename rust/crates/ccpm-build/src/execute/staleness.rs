//! What the incremental build records and compares to skip work.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::digest::digest;
use crate::error::{Error, Result};
use crate::execute::depfile::depfile_prerequisites;
use crate::plan::StepAction;

/// The last modification time of a path, if it can be read.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// The path of the record of what made the output of a step.
fn record_path(action: &StepAction) -> PathBuf {
    let extension = match action {
        // As short as the object's own extension, so a long source path gains no length.
        StepAction::Compile(_) | StepAction::Embed { .. } => "u",
        StepAction::Archive { .. } => "members",
        StepAction::Link { .. } => "link",
    };
    action.output().with_extension(extension)
}

/// The record text of a step, covering everything handed to its tool.
///
/// An embedded data file is recorded by its content, which an older file may replace.
pub(super) fn record(action: &StepAction) -> Result<String> {
    let StepAction::Embed { data_file, .. } = action else {
        return Ok(format!("{action:?}"));
    };
    let content = fs::read(data_file).map_err(|source| Error::Io {
        path: data_file.clone(),
        source,
    })?;
    Ok(format!("{action:?}\n{}", digest(&content)))
}

/// Whether a step must run on its own account.
///
/// Its output is missing, was made from other inputs than `record`, or a file that made it is newer or gone.
/// Those files are its inputs and the headers in its depfile.
pub(super) fn is_stale(action: &StepAction, record: &str) -> bool {
    let Some(output_time) = modified(action.output()) else {
        return true;
    };
    if fs::read_to_string(record_path(action)).ok().as_deref() != Some(record) {
        return true;
    }
    let outdates = |input: &Path| modified(input).is_none_or(|time| time > output_time);
    if action.inputs().any(outdates) {
        return true;
    }
    action
        .depfile()
        .is_some_and(|depfile| lists_an_outdating_file(&depfile, outdates))
}

/// Whether a depfile lists a file that outdates the output, or cannot be read.
fn lists_an_outdating_file(depfile: &Path, outdates: impl Fn(&Path) -> bool) -> bool {
    match fs::read_to_string(depfile) {
        Ok(text) => depfile_prerequisites(&text)
            .iter()
            .any(|prerequisite| outdates(Path::new(prerequisite))),
        // A compiler that lists no header writes no depfile.
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => {
            tracing::warn!(depfile = %depfile.display(), %error, "unreadable depfile, recompiling");
            true
        }
    }
}

/// Run the step that makes an output, and record its inputs once it has succeeded.
///
/// The record is emptied first, so an interrupted step leaves one that matches no inputs.
pub(super) fn make_recorded<T>(
    action: &StepAction,
    record: &str,
    make: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let path = record_path(action);
    write(&path, "")?;
    let made = make()?;
    write(&path, record)?;
    Ok(made)
}

/// Store a record.
fn write(path: &Path, record: &str) -> Result<()> {
    fs::write(path, record).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ccpm_backend::{CompileLanguage, CompileUnit};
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

    /// The compile of one source into one object.
    fn compile(source: &Path, object: &Path) -> StepAction {
        StepAction::Compile(CompileUnit {
            source: source.to_path_buf(),
            object: object.to_path_buf(),
            language: CompileLanguage::C,
            include_dirs: Vec::new(),
            defines: Vec::new(),
            flags: Vec::new(),
        })
    }

    #[test]
    fn an_output_is_stale_on_other_inputs_or_a_newer_input_file() {
        let temp = TempDir::new().unwrap();
        let input = temp.path().join("input.o");
        let action = StepAction::Archive {
            objects: vec![input.clone()],
            output: temp.path().join("libfoo.a"),
        };
        assert!(is_stale(&action, "members"));

        fs::write(&input, "").unwrap();
        fs::write(action.output(), "").unwrap();
        write(&record_path(&action), "members").unwrap();
        set_modified(&input, SystemTime::UNIX_EPOCH);
        assert!(!is_stale(&action, "members"));
        assert!(is_stale(&action, "other members"));

        set_modified(action.output(), SystemTime::UNIX_EPOCH);
        set_modified(&input, SystemTime::now());
        assert!(is_stale(&action, "members"));
    }

    #[test]
    fn a_changed_header_under_a_path_with_a_space_makes_its_object_stale() {
        let temp = TempDir::new().unwrap();
        let source = temp.path().join("main.c");
        let header = temp.path().join("inc dir").join("value.h");
        let object = temp.path().join("main.o");
        fs::create_dir_all(header.parent().unwrap()).unwrap();
        for path in [&source, &header, &object] {
            fs::write(path, "").unwrap();
        }
        // The compiler escapes each space of a path in the depfile it writes.
        let escaped = |path: &Path| path.display().to_string().replace(' ', "\\ ");
        fs::write(
            temp.path().join("main.d"),
            format!(
                "{}: {} \\\n {}\n",
                escaped(&object),
                escaped(&source),
                escaped(&header)
            ),
        )
        .unwrap();
        let action = compile(&source, &object);
        write(&record_path(&action), "unit").unwrap();
        set_modified(&source, SystemTime::UNIX_EPOCH);
        set_modified(&header, SystemTime::UNIX_EPOCH);
        assert!(!is_stale(&action, "unit"));

        set_modified(&header, SystemTime::now() + Duration::from_secs(60));

        assert!(is_stale(&action, "unit"));
    }

    #[test]
    fn a_missing_object_is_always_stale() {
        let action = compile(
            Path::new("source/main.cpp"),
            Path::new("obj/does-not-exist.o"),
        );

        assert!(is_stale(&action, "unit"));
    }
}

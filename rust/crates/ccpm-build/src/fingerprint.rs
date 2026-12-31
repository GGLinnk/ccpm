//! What the incremental build records and compares to skip work.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::iter::repeat_n;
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
///
/// The quoting is that of GNU make, as GCC writes it.
/// A backslash escapes a blank or `#`, `$$` stands for `$`, and any other backslash is literal.
fn depfile_prerequisites(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                let mut backslashes = 1;
                while characters.next_if_eq(&'\\').is_some() {
                    backslashes += 1;
                }
                match characters.peek() {
                    // Before a blank, pairs stand for one backslash and an odd one escapes it.
                    Some(&blank @ (' ' | '\t')) => {
                        word.extend(repeat_n('\\', backslashes >> 1));
                        if backslashes & 1 == 1 {
                            word.push(blank);
                            characters.next();
                        }
                    }
                    Some('#') => {
                        word.extend(repeat_n('\\', backslashes - 1));
                        word.push('#');
                        characters.next();
                    }
                    // A backslash ending a line continues the rule.
                    Some('\r' | '\n') => word.extend(repeat_n('\\', backslashes - 1)),
                    _ => word.extend(repeat_n('\\', backslashes)),
                }
            }
            '$' => {
                characters.next_if_eq(&'$');
                word.push('$');
            }
            ' ' | '\t' | '\r' | '\n' => end_word(&mut words, &mut word),
            _ => word.push(character),
        }
    }
    end_word(&mut words, &mut word);
    words
}

/// Keep a finished word of a depfile as a prerequisite, unless it is empty or names a target.
fn end_word(words: &mut Vec<String>, word: &mut String) {
    if !word.is_empty() && !word.ends_with(':') {
        words.push(word.clone());
    }
    word.clear();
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

/// Run the step that makes an output, and record its inputs once it has succeeded.
///
/// The record is emptied first, so an interrupted step leaves one that matches no inputs.
pub(crate) fn make_recorded(
    record_path: &Path,
    record: &str,
    make: impl FnOnce() -> Result<()>,
) -> Result<()> {
    write(record_path, "")?;
    make()?;
    write(record_path, record)
}

/// A digest of a value, to tell a changed one from the recorded one.
pub(crate) fn digest(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The digest of the content of a file.
pub(crate) fn content_digest(path: &Path) -> Result<u64> {
    let content = fs::read(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(digest(&content))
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

/// Whether an object is missing, or one of the files that built it is newer or gone.
///
/// Those files are its source and the headers in its depfile.
fn is_stale(source: &Path, object: &Path) -> bool {
    let Some(object_time) = modified(object) else {
        return true;
    };
    let outdates = |input: &Path| modified(input).is_none_or(|time| time > object_time);
    if outdates(source) {
        return true;
    }
    let depfile = object.with_extension("d");
    match fs::read_to_string(&depfile) {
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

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
    fn reads_the_quoting_the_compiler_writes() {
        let depfile = "C:\\obj\\a\\ b.o: C:\\src\\a\\ b.c \\\r\n  inc/cost$$.h inc/\\#1.h dir\\\\\\ name.h\r\n";
        assert_eq!(
            depfile_prerequisites(depfile),
            ["C:\\src\\a b.c", "inc/cost$.h", "inc/#1.h", "dir\\ name.h"],
        );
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
        set_modified(&source, SystemTime::UNIX_EPOCH);
        set_modified(&header, SystemTime::UNIX_EPOCH);
        assert!(!is_stale(&source, &object));

        set_modified(&header, SystemTime::now() + Duration::from_secs(60));

        assert!(is_stale(&source, &object));
    }

    #[test]
    fn a_missing_object_is_always_stale() {
        assert!(is_stale(
            Path::new("source/main.cpp"),
            Path::new("obj/does-not-exist.o"),
        ));
    }
}

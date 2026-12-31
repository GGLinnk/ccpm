//! Shared TOML file IO for manifests and lockfiles.

use std::fs;
#[cfg(unix)]
use std::io::ErrorKind;
use std::io::{self, Write};
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempfile::{Builder, NamedTempFile};

use crate::error::{Error, Result};

/// Parse a value from TOML text.
pub(crate) fn parse_str<T: DeserializeOwned>(text: &str) -> Result<T> {
    toml::from_str(text).map_err(|source| Error::Parse { source })
}

/// Read the text of a file.
pub(crate) fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

/// Read a manifest file and parse it, naming the file when it does not parse.
pub(crate) fn read_manifest_file<T: DeserializeOwned>(path: &Path) -> Result<T> {
    parse_file(&read_text(path)?, path)
}

/// Parse the text of the file at `path` as TOML, naming the file when it does not parse.
pub(crate) fn parse_file<T: DeserializeOwned>(text: &str, path: &Path) -> Result<T> {
    toml::from_str(text).map_err(|source| Error::ParseFile {
        path: path.to_path_buf(),
        source: Box::new(source),
    })
}

/// Serialize a value to TOML text.
pub(crate) fn to_string<T: Serialize>(value: &T) -> Result<String> {
    toml::to_string(value).map_err(|source| Error::Serialize { source })
}

/// Serialize a value and write it to a file as TOML, replacing the file in one step.
///
/// An interruption leaves the old file or the new one, never a part of either.
pub(crate) fn write_file<T: Serialize>(value: &T, path: &Path) -> Result<()> {
    let text = to_string(value)?;
    replace_file(path, text.as_bytes()).map_err(|source| Error::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Write `content` beside the file at `path`, then rename it over that file.
fn replace_file(path: &Path, content: &[u8]) -> io::Result<()> {
    // The file a link names is replaced, and the link stays.
    let target = if path.is_symlink() {
        fs::canonicalize(path)?
    } else {
        path.to_path_buf()
    };
    let directory = target
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut staged = staging_file(directory)?;
    staged.write_all(content)?;
    keep_mode(&target, &staged)?;
    // The content is on disk before the name points at it.
    staged.as_file().sync_all()?;
    staged.persist(&target).map_err(|failed| failed.error)?;
    Ok(())
}

/// A temporary file of `directory`, created with the mode a new file takes.
#[cfg(unix)]
fn staging_file(directory: &Path) -> io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;

    Builder::new()
        .permissions(fs::Permissions::from_mode(crate::constants::NEW_FILE_MODE))
        .tempfile_in(directory)
}

/// A temporary file of `directory`.
#[cfg(not(unix))]
fn staging_file(directory: &Path) -> io::Result<NamedTempFile> {
    Builder::new().tempfile_in(directory)
}

/// Give `staged` the mode of the file it replaces, when there is one.
#[cfg(unix)]
fn keep_mode(replaced: &Path, staged: &NamedTempFile) -> io::Result<()> {
    match fs::metadata(replaced) {
        Ok(metadata) => staged.as_file().set_permissions(metadata.permissions()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// A file has no mode to keep on this system.
#[cfg(not(unix))]
fn keep_mode(_replaced: &Path, _staged: &NamedTempFile) -> io::Result<()> {
    Ok(())
}

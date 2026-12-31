//! Shared TOML file IO for manifests and lockfiles.

use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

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

/// Serialize a value and write it to a file as TOML.
pub(crate) fn write_file<T: Serialize>(value: &T, path: &Path) -> Result<()> {
    let text = to_string(value)?;
    fs::write(path, text).map_err(|source| Error::Write {
        path: path.to_path_buf(),
        source,
    })
}

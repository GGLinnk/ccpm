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

/// Read a file and parse its contents as TOML.
pub(crate) fn read_file<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse_str(&text)
}

/// Read a manifest file and parse it, naming the file when it does not parse.
pub(crate) fn read_manifest_file<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&text).map_err(|source| Error::ParseFile {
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

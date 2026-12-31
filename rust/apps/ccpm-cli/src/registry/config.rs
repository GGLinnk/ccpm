//! The `.ccpm/config.toml` files.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

/// One `.ccpm/config.toml` file.
#[derive(Debug)]
pub struct Config {
    path: PathBuf,
    content: Content,
}

/// What a configuration file holds.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Content {
    /// Registry settings.
    registry: RegistryConfig,
}

/// The `[registry]` configuration table.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RegistryConfig {
    /// The default ccpkg registry URL.
    default: Option<String>,
}

impl Config {
    /// The file of `directory`, when it has one.
    ///
    /// # Errors
    ///
    /// A file that cannot be read or parsed.
    pub fn read(directory: &Path) -> Result<Option<Self>> {
        let path = directory.join(".ccpm").join("config.toml");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(error).with_context(|| format!("reading {}", path.display()));
            }
        };
        let content =
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        Ok(Some(Config { path, content }))
    }

    /// The first file found from `start` upward.
    ///
    /// # Errors
    ///
    /// The errors of [`Config::read`].
    pub fn find(start: &Path) -> Result<Option<Self>> {
        start
            .ancestors()
            .find_map(|directory| Self::read(directory).transpose())
            .transpose()
    }

    /// Where the file is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The registry the file names, if it names one.
    pub fn registry(&self) -> Option<&str> {
        self.content.registry.default.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_config(directory: &Path, text: &str) {
        let config = directory.join(".ccpm");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("config.toml"), text).unwrap();
    }

    #[test]
    fn a_directory_without_a_file_has_none() {
        let temp = tempfile::TempDir::new().unwrap();

        assert!(Config::read(temp.path()).unwrap().is_none());
    }

    #[test]
    fn finds_the_first_file_upward() {
        let temp = tempfile::TempDir::new().unwrap();
        write_config(
            temp.path(),
            "[registry]\ndefault = \"https://example.invalid\"\n",
        );
        let below = temp.path().join("a").join("b");
        std::fs::create_dir_all(&below).unwrap();

        let config = Config::find(&below).unwrap().unwrap();

        assert_eq!(config.registry(), Some("https://example.invalid"));
        assert_eq!(config.path(), temp.path().join(".ccpm").join("config.toml"));
    }

    #[test]
    fn refuses_a_file_that_is_not_a_configuration() {
        let temp = tempfile::TempDir::new().unwrap();
        write_config(temp.path(), "[registry\n");

        assert!(Config::find(temp.path()).is_err());
    }
}

//! ccpm configuration.
//!
//! Configuration is read from a `.ccpm/config.toml` file, searched upward
//! from the working directory. An absent file leaves the built-in defaults.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

/// The built-in default ccpkg registry.
const DEFAULT_REGISTRY: &str = "https://pkg.ccpm-rs.com";

/// The ccpm configuration.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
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
    /// Load the configuration, searching `.ccpm/config.toml` upward from
    /// `start`. An absent file yields the defaults; a malformed one errors.
    pub fn load(start: &Path) -> Result<Self> {
        for directory in start.ancestors() {
            let path = directory.join(".ccpm").join("config.toml");
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    return toml::from_str(&text)
                        .with_context(|| format!("parsing {}", path.display()));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(error).with_context(|| format!("reading {}", path.display()));
                }
            }
        }
        Ok(Config::default())
    }

    /// The default ccpkg registry URL.
    pub fn default_registry(&self) -> &str {
        self.registry.default.as_deref().unwrap_or(DEFAULT_REGISTRY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_the_built_in_registry() {
        let temp = tempfile::TempDir::new().unwrap();
        let config = Config::load(temp.path()).unwrap();
        assert_eq!(config.default_registry(), DEFAULT_REGISTRY);
    }

    #[test]
    fn reads_the_registry_from_a_config_file() {
        let temp = tempfile::TempDir::new().unwrap();
        let config_dir = temp.path().join(".ccpm");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("config.toml"),
            "[registry]\ndefault = \"https://example.invalid\"\n",
        )
        .unwrap();
        let config = Config::load(temp.path()).unwrap();
        assert_eq!(config.default_registry(), "https://example.invalid");
    }
}

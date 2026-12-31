//! The API tokens of the user, each with the registry it was given for.

use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use ccpm_ccpkg::CcpkgRegistry;
use serde::{Deserialize, Serialize};

/// The tokens of `<home>/.ccpm/credentials.toml`, by registry address.
///
/// It implements no `Debug`, which would print the tokens.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Credentials {
    registries: BTreeMap<String, Credential>,
}

/// What one registry knows its user by.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    token: String,
}

impl Credentials {
    /// Where the credentials of the user of `home` are stored.
    pub fn path(home: &Path) -> PathBuf {
        home.join(".ccpm").join("credentials.toml")
    }

    /// The credentials stored at `path`, none when there is no file.
    ///
    /// # Errors
    ///
    /// A file that cannot be read, or that does not hold credentials.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => {
                return Err(error).with_context(|| format!("reading {}", path.display()));
            }
        };
        // The parse error quotes the file, which holds tokens, so it is not chained.
        toml::from_str(&text).map_err(|_| {
            anyhow!(
                "{} does not hold ccpm credentials; correct or remove it, then run `ccpm login`",
                path.display(),
            )
        })
    }

    /// The token given for `registry`.
    pub fn token(&self, registry: &CcpkgRegistry) -> Option<&str> {
        self.registries
            .get(registry.root())
            .map(|credential| credential.token.as_str())
    }

    /// Record `token` as the one of `registry`.
    pub fn set(&mut self, registry: &CcpkgRegistry, token: &str) {
        self.registries.insert(
            registry.root().to_owned(),
            Credential {
                token: token.to_owned(),
            },
        );
    }

    /// Replace the file at `path`, which on Unix only its owner can read.
    ///
    /// # Errors
    ///
    /// Any failure to write it, the file then left as it was.
    pub fn save(&self, path: &Path) -> Result<()> {
        let directory = path
            .parent()
            .context("the credentials path has no parent")?;
        std::fs::create_dir_all(directory)
            .with_context(|| format!("creating {}", directory.display()))?;
        let text = toml::to_string(self).context("serializing the credentials")?;
        replace(directory, path, &text).with_context(|| format!("writing {}", path.display()))
    }
}

/// Write `text` to a new file of `directory`, then give it the name `path`.
fn replace(directory: &Path, path: &Path, text: &str) -> io::Result<()> {
    #[cfg(unix)]
    let mut file = tempfile::Builder::new()
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(
            crate::constants::OWNER_ONLY_MODE,
        ))
        .tempfile_in(directory)?;
    #[cfg(not(unix))]
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(text.as_bytes())?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn registry(address: &str) -> CcpkgRegistry {
        CcpkgRegistry::new(address).unwrap()
    }

    #[test]
    fn keeps_one_token_per_registry() {
        let home = TempDir::new().unwrap();
        let path = Credentials::path(home.path());
        for (address, token) in [
            ("https://one.invalid", "first"),
            ("https://two.invalid", "second"),
            ("https://one.invalid/", "third"),
        ] {
            let mut credentials = Credentials::load(&path).unwrap();
            credentials.set(&registry(address), token);
            credentials.save(&path).unwrap();
        }

        let stored = Credentials::load(&path).unwrap();

        assert_eq!(
            stored.token(&registry("https://one.invalid")),
            Some("third")
        );
        assert_eq!(
            stored.token(&registry("https://two.invalid")),
            Some("second")
        );
        assert_eq!(stored.token(&registry("https://three.invalid")), None);
    }

    #[test]
    fn refuses_a_file_it_cannot_read_without_quoting_it() {
        let home = TempDir::new().unwrap();
        let path = home.path().join("credentials.toml");
        std::fs::write(&path, "hunter2-token-value\n").unwrap();

        let Err(error) = Credentials::load(&path) else {
            panic!("a bare token was read as credentials");
        };

        let printed = format!("{error:?}");
        assert!(!printed.contains("hunter2"), "{printed}");
        assert!(printed.contains("ccpm login"), "{printed}");
    }
}

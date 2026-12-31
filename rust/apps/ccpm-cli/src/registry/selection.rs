//! Which registry a command addresses.
//!
//! The token of a registry goes to no other, so what names the registry decides who receives it.

use std::path::Path;

use anyhow::{Context, Result};
use ccpm_ccpkg::CcpkgRegistry;

use crate::registry::config::Config;
use crate::registry::defaults::DEFAULT_REGISTRY;

/// The registry `publish` addresses.
///
/// `named`, from the command line or its variable, comes first.
/// The project's configuration comes next, then the user's, then the built-in registry.
///
/// # Errors
///
/// A configuration file that cannot be read, or an address that is not HTTPS.
pub fn publish_registry(named: Option<&str>, project: &Path, home: &Path) -> Result<CcpkgRegistry> {
    let project = Config::find(project)?;
    let in_project = project.as_ref().and_then(Config::registry);
    let chosen = match named.or(in_project) {
        Some(address) => registry_at(address)?,
        None => user_registry(home)?,
    };
    if let Some(config) = &project {
        warn_of_another(config, &chosen);
    }
    Ok(chosen)
}

/// The registry `login` records a token for.
///
/// `named`, from the command line or its variable, comes first.
/// The user's configuration comes next, then the built-in registry.
/// A project's file never names it: whoever wrote that file would receive the token.
///
/// # Errors
///
/// A configuration file of the user that cannot be read, or an address that is not HTTPS.
pub fn login_registry(named: Option<&str>, project: &Path, home: &Path) -> Result<CcpkgRegistry> {
    let chosen = match named {
        Some(address) => registry_at(address)?,
        None => user_registry(home)?,
    };
    match Config::find(project) {
        Ok(Some(config)) => warn_of_another(&config, &chosen),
        Ok(None) => {}
        Err(error) => eprintln!("warning: {error:#}"),
    }
    Ok(chosen)
}

/// The registry of the user's configuration, else the built-in one.
fn user_registry(home: &Path) -> Result<CcpkgRegistry> {
    let user = Config::read(home)?;
    registry_at(
        user.as_ref()
            .and_then(Config::registry)
            .unwrap_or(DEFAULT_REGISTRY),
    )
}

/// The registry at `address`.
fn registry_at(address: &str) -> Result<CcpkgRegistry> {
    CcpkgRegistry::new(address).context("the registry URL is invalid")
}

/// Say which registry `config` names, when the command addresses another.
fn warn_of_another(config: &Config, chosen: &CcpkgRegistry) {
    let Some(named) = config.registry() else {
        return;
    };
    // An address no registry has is another one too.
    if CcpkgRegistry::new(named).map_or(true, |registry| registry.root() != chosen.root()) {
        eprintln!(
            "warning: {} names the registry {named}, while this command addresses {}",
            config.path().display(),
            chosen.root(),
        );
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    /// A directory whose configuration names `registry`.
    fn configured(registry: &str) -> TempDir {
        let temp = TempDir::new().unwrap();
        let config = temp.path().join(".ccpm");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            config.join("config.toml"),
            format!("[registry]\ndefault = \"{registry}\"\n"),
        )
        .unwrap();
        temp
    }

    #[test]
    fn publish_takes_the_name_then_the_project_then_the_user() {
        let project = configured("https://project.invalid/");
        let home = configured("https://user.invalid");
        let empty = TempDir::new().unwrap();
        let of = |named, project: &TempDir| {
            publish_registry(named, project.path(), home.path())
                .unwrap()
                .root()
                .to_owned()
        };

        assert_eq!(
            of(Some("https://named.invalid"), &project),
            "https://named.invalid"
        );
        assert_eq!(of(None, &project), "https://project.invalid");
        assert_eq!(of(None, &empty), "https://user.invalid");
    }

    #[test]
    fn falls_back_to_the_built_in_registry() {
        let empty = TempDir::new().unwrap();

        let chosen = publish_registry(None, empty.path(), empty.path()).unwrap();

        assert_eq!(chosen.root(), DEFAULT_REGISTRY);
    }

    #[test]
    fn login_never_takes_the_registry_of_a_project() {
        let project = configured("https://project.invalid");
        let home = TempDir::new().unwrap();

        let chosen = login_registry(None, project.path(), home.path()).unwrap();

        assert_eq!(chosen.root(), DEFAULT_REGISTRY);
    }
}

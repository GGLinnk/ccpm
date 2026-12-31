//! devkitPro installation discovery.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Error, Result};
use crate::host::exe_name;

/// A discovered devkitPro installation.
#[derive(Debug, Clone)]
pub struct Devkitpro {
    root: PathBuf,
}

impl Devkitpro {
    /// The pacman root directory ccpm installs devkitPro packages under.
    ///
    /// devkitPro packages are extracted here; their `opt/devkitpro/...`
    /// entries place the toolchain tree at [`Devkitpro::default_root`].
    pub fn install_prefix() -> Result<PathBuf> {
        let home = home::home_dir().ok_or(Error::NoHomeDirectory)?;
        Ok(home.join(".ccpm").join("toolchains").join("dkpm"))
    }

    /// The devkitPro installation root inside the install prefix.
    ///
    /// devkitPro packages carry `opt/devkitpro/...` paths, so the toolchain
    /// tree lands one `opt/devkitpro` below [`Devkitpro::install_prefix`].
    pub fn default_root() -> Result<PathBuf> {
        Ok(Self::install_prefix()?.join("opt").join("devkitpro"))
    }

    /// Discover the installation at the ccpm-managed toolchain root.
    ///
    /// Fails when the root is absent, which is the signal that the toolchain
    /// has not been installed yet.
    pub fn discover() -> Result<Self> {
        Self::from_root(Self::default_root()?)
    }

    /// Build an installation rooted at `root`, verifying it is a directory.
    pub fn from_root(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        if !root.is_dir() {
            return Err(Error::DevkitproNotFound { searched: root });
        }
        Ok(Devkitpro { root })
    }

    /// The installation root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The directory holding architecture-agnostic devkitPro tools, such as
    /// `elf2nro`, `nacptool`, `bin2s`, `build_romfs`, and `nxlink`.
    pub fn tools_bin(&self) -> PathBuf {
        self.root.join("tools").join("bin")
    }

    /// The path to an architecture-agnostic devkitPro tool.
    pub fn tool(&self, name: &str) -> PathBuf {
        self.tools_bin().join(exe_name(name))
    }

    /// Set the devkitPro environment variables a child tool process needs.
    ///
    /// The devkitA64 compiler and the devkitPro tools resolve their specs,
    /// sysroot, and data files through `DEVKITPRO` and `DEVKITA64`.
    pub fn apply_env(&self, command: &mut Command) {
        command.env("DEVKITPRO", &self.root);
        command.env("DEVKITA64", self.root.join("devkitA64"));
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn the_devkitpro_root_sits_under_the_install_prefix() {
        let prefix = Devkitpro::install_prefix().expect("a home directory is available");
        let root = Devkitpro::default_root().expect("a home directory is available");
        assert!(root.starts_with(&prefix));
        assert!(root.ends_with(Path::new("opt").join("devkitpro")));
    }

    #[test]
    fn accepts_an_existing_root() {
        let temp = TempDir::new().unwrap();
        let devkitpro = Devkitpro::from_root(temp.path()).unwrap();
        assert_eq!(devkitpro.root(), temp.path());
    }

    #[test]
    fn rejects_a_missing_root() {
        let temp = TempDir::new().unwrap();
        let missing = temp.path().join("absent");
        assert!(matches!(
            Devkitpro::from_root(&missing),
            Err(Error::DevkitproNotFound { searched }) if searched == missing,
        ));
    }
}

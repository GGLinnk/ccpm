//! Output directory layout of a build.

use std::fs;
use std::path::{Path, PathBuf};

use ccpm_core::{Profile, Target};

use crate::error::{Error, Result};

/// The filesystem layout of a build's output directory,
/// `<package>/target/<target>/<profile>`.
#[derive(Debug, Clone)]
pub struct BuildLayout {
    profile_dir: PathBuf,
}

impl BuildLayout {
    /// Build the layout for a package, target, and profile.
    pub fn new(package_root: &Path, target: &Target, profile: Profile) -> Self {
        let profile_dir = package_root
            .join("target")
            .join(target.as_str())
            .join(profile.as_str());
        BuildLayout { profile_dir }
    }

    /// The profile output directory.
    pub fn profile_dir(&self) -> &Path {
        &self.profile_dir
    }

    /// The directory holding compiled object files.
    pub fn object_dir(&self) -> PathBuf {
        self.profile_dir.join("obj")
    }

    /// The directory holding built dependency archives.
    pub fn deps_dir(&self) -> PathBuf {
        self.profile_dir.join("deps")
    }

    /// The static-archive path for a dependency package.
    ///
    /// The archive is named `lib<package>.a` so it links as `-l<package>`.
    pub fn archive_for(&self, package_name: &str) -> PathBuf {
        self.deps_dir().join(format!("lib{package_name}.a"))
    }

    /// The object-file path for a source file.
    ///
    /// The source path is sanitised into a single flat name so that sources
    /// merged from different library roots cannot collide.
    pub fn object_for(&self, source: &Path) -> PathBuf {
        let sanitised: String = source
            .to_string_lossy()
            .chars()
            .map(|character| {
                if character.is_alphanumeric() || character == '.' || character == '-' {
                    character
                } else {
                    '_'
                }
            })
            .collect();
        self.object_dir().join(format!("{sanitised}.o"))
    }

    /// The linked ELF path for a package.
    pub fn elf(&self, package_name: &str) -> PathBuf {
        self.profile_dir.join(format!("{package_name}.elf"))
    }

    /// The compile-flag fingerprint file path.
    pub fn fingerprint(&self) -> PathBuf {
        self.profile_dir.join("fingerprint")
    }
}

/// Create a directory and every missing parent.
pub(crate) fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_outputs_under_the_profile_directory() {
        let layout = BuildLayout::new(
            Path::new("/proj"),
            &Target::new("switch").unwrap(),
            Profile::Release,
        );
        assert!(layout.profile_dir().ends_with("target/switch/release"));
    }

    #[test]
    fn object_names_are_collision_free_and_valid() {
        let layout = BuildLayout::new(
            Path::new("/proj"),
            &Target::new("switch").unwrap(),
            Profile::Dev,
        );
        let one = layout.object_for(Path::new("source/main.cpp"));
        let two = layout.object_for(Path::new("libs/displaylib/source/main.cpp"));
        assert_ne!(one, two);
        assert!(one.file_name().unwrap().to_string_lossy().ends_with(".o"));
    }
}

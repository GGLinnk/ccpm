//! Output directory layout of a build.

use std::fs;
use std::path::{Path, PathBuf};

use ccpm_core::{Profile, Target};

use crate::error::{Error, Result};
use crate::fingerprint::digest;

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
    /// The name follows the `lib<package>.a` convention of static libraries.
    pub fn archive_for(&self, package_name: &str) -> PathBuf {
        self.deps_dir().join(format!("lib{package_name}.a"))
    }

    /// The directory holding the objects of one static library dependency.
    pub(crate) fn dependency_object_dir(&self, package_name: &str) -> PathBuf {
        self.object_dir().join(package_name)
    }

    /// The object-file path of a source file among the application's objects.
    pub fn object_for(&self, source: &Path) -> PathBuf {
        object_path(&self.object_dir(), source)
    }

    /// The linked ELF path for a package.
    pub fn elf(&self, package_name: &str) -> PathBuf {
        self.profile_dir.join(format!("{package_name}.elf"))
    }

    /// The path of the record of the last link's inputs.
    pub fn fingerprint(&self) -> PathBuf {
        self.profile_dir.join("fingerprint")
    }
}

/// The object-file path of a source file within one object directory.
///
/// The name is that of the source file, then a digest of its whole path.
/// The digest tells apart the files of one name, whatever their directories.
pub(crate) fn object_path(object_dir: &Path, source: &Path) -> PathBuf {
    let file_name = source.file_name().unwrap_or_default().to_string_lossy();
    object_dir.join(format!("{file_name}-{:016x}.o", digest(source)))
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
    fn dependencies_have_their_own_archive_and_object_directory() {
        let layout = BuildLayout::new(
            Path::new("/proj"),
            &Target::new("switch").unwrap(),
            Profile::Dev,
        );
        assert!(
            layout
                .archive_for("alpha")
                .ends_with("target/switch/dev/deps/libalpha.a")
        );
        assert!(
            layout
                .dependency_object_dir("alpha")
                .ends_with("target/switch/dev/obj/alpha")
        );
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
        assert_ne!(
            layout.object_for(Path::new("source/a_b.cpp")),
            layout.object_for(Path::new("source/a/b.cpp")),
        );
        let name = one.file_name().unwrap().to_string_lossy();
        assert!(
            name.starts_with("main.cpp-") && name.ends_with(".o"),
            "{name}"
        );
    }
}

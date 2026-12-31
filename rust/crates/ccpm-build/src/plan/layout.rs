//! Output directory layout of a build.

use std::path::{Path, PathBuf};

use ccpm_core::{Profile, Target};

use crate::digest::digest;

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

    /// The directory holding the objects of one package.
    fn package_object_dir(&self, package_name: &str) -> PathBuf {
        self.object_dir().join(package_name)
    }

    /// The object-file path of a source or data file among the objects of one package.
    ///
    /// The name is that of the file, then a digest of its whole path.
    /// The digest tells apart the files of one name, whatever their directories.
    pub fn object_for(&self, package_name: &str, input: &Path) -> PathBuf {
        let file_name = input.file_name().unwrap_or_default().to_string_lossy();
        self.package_object_dir(package_name)
            .join(format!("{file_name}-{:016x}.o", digest(input)))
    }

    /// The linked ELF path for a package.
    pub fn elf(&self, package_name: &str) -> PathBuf {
        self.profile_dir.join(format!("{package_name}.elf"))
    }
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
                .package_object_dir("alpha")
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
        let object = |source: &str| layout.object_for("app", Path::new(source));
        let one = object("source/main.cpp");
        let two = object("libs/displaylib/source/main.cpp");
        assert_ne!(one, two);
        assert_ne!(object("source/a_b.cpp"), object("source/a/b.cpp"));
        assert_ne!(
            one,
            layout.object_for("other", Path::new("source/main.cpp"))
        );
        let name = one.file_name().unwrap().to_string_lossy();
        assert!(
            name.starts_with("main.cpp-") && name.ends_with(".o"),
            "{name}"
        );
    }
}

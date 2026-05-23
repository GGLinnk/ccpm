//! The generic build-toolchain abstraction.

use std::path::PathBuf;

use ccpm_core::Target;

/// A C and C++ build toolchain.
///
/// A toolchain provides the compilers plus the flags, search paths, and
/// libraries a build must use to target a platform with it. devkitPro is the
/// first implementation; system and cross toolchains implement the same
/// trait, so the build layer never depends on a specific toolchain.
pub trait Toolchain {
    /// The build target this toolchain produces artifacts for.
    fn target(&self) -> Target;

    /// The C compiler executable.
    fn c_compiler(&self) -> PathBuf;

    /// The C++ compiler executable.
    fn cxx_compiler(&self) -> PathBuf;

    /// Flags applied to every translation unit.
    fn compile_flags(&self) -> Vec<String>;

    /// Flags applied to every link.
    fn link_flags(&self) -> Vec<String>;

    /// Preprocessor defines the target mandates.
    fn target_defines(&self) -> Vec<String>;

    /// System include directories the toolchain provides.
    fn system_include_dirs(&self) -> Vec<PathBuf>;

    /// System library directories the toolchain provides.
    fn system_library_dirs(&self) -> Vec<PathBuf>;

    /// Libraries every artifact links against.
    fn default_libraries(&self) -> Vec<String>;
}

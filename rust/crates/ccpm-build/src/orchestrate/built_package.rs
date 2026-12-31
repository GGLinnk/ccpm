//! What a build made of one selected package.

use std::path::PathBuf;

/// The file a build made of one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltPackage {
    /// The package name.
    pub name: String,
    /// The packaged artifact of an application, or the static library of a library.
    pub artifact: PathBuf,
    /// The linked executable, which an application alone has.
    pub executable: Option<PathBuf>,
}

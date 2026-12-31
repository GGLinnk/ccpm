//! The path dependencies reached from a consumer.

mod directory_spellings;
mod path_dependencies;
mod path_package;

pub(super) use directory_spellings::DirectorySpellings;
pub(super) use path_dependencies::PathDependencies;
pub(crate) use path_dependencies::path_directories;
use path_package::PathPackage;

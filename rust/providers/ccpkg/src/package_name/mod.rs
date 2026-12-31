//! The package names a ccpkg registry can store and serve.
//!
//! The grammar is pacman's, which the mirrored packages follow.
//! Such a name is one file name on every host, and one URL segment without encoding.

mod check;
mod constants;
mod error;

pub use check::check_package_name;
pub use constants::MAX_REGISTRY_NAME_BYTES;
pub use error::PackageNameError;

//! Workspace root and member discovery with profile and setting merge.

mod discover;
mod error;
mod loaded_package;
mod workspace_root;

pub use discover::{MANIFEST_FILE_NAME, find_manifest_upward, manifests_upward};
pub use error::{Error, Result};
pub use loaded_package::LoadedPackage;
pub use workspace_root::WorkspaceRoot;

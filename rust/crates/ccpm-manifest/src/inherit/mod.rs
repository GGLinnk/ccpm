//! What a manifest takes from the root of its workspace.

mod enclosing_workspace;
mod error;
mod member_entry;
mod read_manifest;
mod rebase;
mod substitute;

pub use enclosing_workspace::EnclosingWorkspace;
pub use error::InheritanceError;
pub(crate) use read_manifest::read_manifest;

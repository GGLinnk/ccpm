//! Why a manifest cannot take what it asks of its workspace.

use std::path::PathBuf;

/// A failure to complete a manifest from its workspace root.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InheritanceError {
    /// A manifest inherits an entry, and no workspace encloses it.
    #[error("{manifest} inherits `{entry}`, but no manifest at or above it declares [workspace]")]
    NoWorkspace {
        /// The manifest that inherits.
        manifest: PathBuf,
        /// The inherited entry.
        entry: String,
    },

    /// A manifest inherits an entry its workspace root does not declare.
    #[error("{manifest} inherits `{entry}`, but {root_manifest} declares no `{root_entry}`")]
    MissingAtRoot {
        /// The manifest that inherits.
        manifest: PathBuf,
        /// The inherited entry.
        entry: String,
        /// The manifest of the workspace root.
        root_manifest: PathBuf,
        /// The entry the root would have to declare.
        root_entry: String,
    },

    /// An inherited entry holds something it may not beside `workspace = true`.
    #[error("{manifest}: `{entry}` takes `workspace = true` and {beside}")]
    Malformed {
        /// The manifest that inherits.
        manifest: PathBuf,
        /// The entry.
        entry: String,
        /// What the entry may hold beside the marker, as the end of the sentence.
        beside: &'static str,
        /// Why the entry does not read, none when it reads and sets `workspace` to false.
        #[source]
        source: Option<Box<toml::de::Error>>,
    },

    /// `package.workspace` names a directory holding no manifest.
    #[error("{manifest} names {named} as its workspace, which has no ccpm.toml")]
    NamedWorkspaceMissing {
        /// The manifest naming its workspace.
        manifest: PathBuf,
        /// The directory named.
        named: PathBuf,
    },

    /// `package.workspace` names a manifest that is no workspace root.
    #[error("{manifest} names {named} as its workspace, which declares no [workspace]")]
    NotAWorkspace {
        /// The manifest naming its workspace.
        manifest: PathBuf,
        /// The directory named.
        named: PathBuf,
    },

    /// The directory of a manifest could not be resolved.
    #[error("failed to resolve the directory {path}")]
    Directory {
        /// The directory.
        path: PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: std::io::Error,
    },
}

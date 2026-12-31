//! Error type for ccpm-workspace.

use std::path::PathBuf;

use ccpm_core::{BackendKind, Target};

/// An error produced while discovering a project or choosing what to do with it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No `ccpm.toml` was found at the start directory or any parent.
    #[error("no ccpm.toml found in {start} or any parent directory")]
    ManifestNotFound {
        /// The directory the upward search started from.
        start: PathBuf,
    },

    /// The discovered manifest describes no package.
    #[error("manifest {manifest_path} declares no [package] section")]
    NotAPackage {
        /// The manifest that lacked a `[package]` section.
        manifest_path: PathBuf,
    },

    /// A directory listed in `[workspace.members]` has no manifest.
    #[error("workspace member directory {member} has no ccpm.toml")]
    MemberManifestMissing {
        /// The member directory missing a `ccpm.toml`.
        member: PathBuf,
    },

    /// An entry of `members` or `default-members` is not a valid pattern.
    #[error("{pattern:?} is not a valid member pattern")]
    MemberPattern {
        /// The entry.
        pattern: String,
        /// Where the pattern breaks.
        #[source]
        source: glob::PatternError,
    },

    /// The directories a member pattern matches could not be listed.
    #[error("the directories matching {pattern:?} could not be listed")]
    MemberSearch {
        /// The entry.
        pattern: String,
        /// The underlying failure.
        #[source]
        source: glob::GlobError,
    },

    /// A member entry, or the root it is below, is not Unicode, as a pattern must be.
    #[error("{path} is not Unicode, which a member entry and its workspace root must be")]
    PatternPathNotUnicode {
        /// The path.
        path: PathBuf,
    },

    /// A directory of the project could not be resolved.
    #[error("failed to resolve the directory {path}")]
    Directory {
        /// The directory.
        path: PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: std::io::Error,
    },

    /// Two members declare one package name, whatever its letter case.
    #[error(
        "{first_directory} declares package {first_name:?} and \
         {second_directory} declares {second_name:?}: one name takes one member"
    )]
    DuplicateMemberName {
        /// The name the first member declares.
        first_name: String,
        /// The directory of the first member.
        first_directory: PathBuf,
        /// The name the second member declares.
        second_name: String,
        /// The directory of the second member.
        second_directory: PathBuf,
    },

    /// A selected package is no member of the project.
    #[error("{name:?} is no package of the project, which has: {}", .members.join(", "))]
    UnknownPackage {
        /// The name asked for.
        name: String,
        /// The names of the members.
        members: Vec<String>,
    },

    /// A `default-members` entry names a directory that is no member.
    #[error("default member {directory} is no member of the workspace")]
    DefaultMemberNotAMember {
        /// The directory named.
        directory: PathBuf,
    },

    /// A workspace has no package at all.
    #[error("the workspace at {root} has no member")]
    NoMembers {
        /// The workspace root.
        root: PathBuf,
    },

    /// A selection leaves no package.
    #[error("no package of {root} is selected")]
    NothingSelected {
        /// The project root.
        root: PathBuf,
    },

    /// A package has no target to build when none is named.
    #[error(
        "package {package:?} has no target to build: declare one in [targets], \
         mark one `default = true` among several, or name one"
    )]
    NoTarget {
        /// The package.
        package: String,
    },

    /// A required package does not declare the target.
    #[error("target {target} is not declared in the [targets] of package {package:?}")]
    TargetNotDeclared {
        /// The package.
        package: String,
        /// The target asked for.
        target: Target,
    },

    /// A target of a package lists no backend.
    #[error("target {target} of package {package:?} declares no backend")]
    NoBackend {
        /// The package.
        package: String,
        /// The target.
        target: Target,
    },

    /// The backend asked for is not among those a package lists for the target.
    #[error("backend {backend} is not a candidate for target {target} of package {package:?}")]
    BackendNotCandidate {
        /// The package.
        package: String,
        /// The target.
        target: Target,
        /// The backend asked for.
        backend: BackendKind,
    },

    /// No selected package declares the target.
    #[error("no selected package declares the target {target}")]
    NothingForTarget {
        /// The target asked for.
        target: Target,
    },

    /// A manifest could not be read, parsed, completed or validated.
    #[error(transparent)]
    Manifest(#[from] ccpm_manifest::Error),
}

/// Result alias for fallible ccpm-workspace operations.
pub type Result<T> = core::result::Result<T, Error>;

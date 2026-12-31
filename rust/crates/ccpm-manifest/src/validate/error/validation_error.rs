//! Why a manifest breaks the schema.

use crate::validate::error::FeatureTableError;

/// A manifest schema violation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ValidationError {
    /// The manifest declares none of `[package]`, `[lib]`, or `[workspace]`.
    #[error("manifest declares no [package], [lib], or [workspace] section")]
    Empty,

    /// A package was declared with an empty name.
    #[error("package name must not be empty")]
    EmptyPackageName,

    /// A package name is `.` or `..`, which names a directory already there.
    #[error("package name {name:?} refers to a directory")]
    PackageNameIsDirectoryReference {
        /// The offending package name.
        name: String,
    },

    /// A package name holds a path separator or a character no file name may hold.
    #[error("package name {name:?} holds {character:?}, which a file name cannot")]
    PackageNameForbiddenCharacter {
        /// The offending package name.
        name: String,
        /// The first character refused.
        character: char,
    },

    /// A package name ends with a dot or a space.
    #[error("package name {name:?} ends with a dot or a space, which Windows drops")]
    PackageNameTrailingDotOrSpace {
        /// The offending package name.
        name: String,
    },

    /// A package name stands for a Windows device.
    #[error("package name {name:?} stands for the Windows device {device}")]
    PackageNameIsDevice {
        /// The offending package name.
        name: String,
        /// The device the name stands for.
        device: &'static str,
    },

    /// A package name is too long to name the files made from it.
    #[error("package name {name:?} is {bytes} bytes long, over the limit of {maximum}")]
    PackageNameTooLong {
        /// The offending package name.
        name: String,
        /// The length of the name in bytes.
        bytes: usize,
        /// The longest name accepted, in bytes.
        maximum: usize,
    },

    /// A package is `kind = \"lib\"` but carries no `[lib]` section.
    #[error("package {name:?} has kind \"lib\" but declares no [lib] section")]
    LibWithoutLibSection {
        /// The offending package name.
        name: String,
    },

    /// A package is `kind = \"app\"` but also carries a `[lib]` section.
    #[error("package {name:?} has kind \"app\" but also declares a [lib] section")]
    AppWithLibSection {
        /// The offending package name.
        name: String,
    },

    /// A dependency was declared under an empty name.
    #[error("dependency name must not be empty")]
    EmptyDependencyName,

    /// A declared target lists no backend to build it.
    #[error("target {target:?} declares no backend")]
    TargetWithoutBackend {
        /// The target with an empty backend list.
        target: String,
    },

    /// The `[features]` table cannot be used.
    #[error(transparent)]
    Features(#[from] FeatureTableError),

    /// A dependency asks for something else than the name of a feature.
    #[error(
        "dependency {dependency:?} asks for {feature:?}: `features` holds feature names, \
         without `dep:` or `/`"
    )]
    RequestedFeatureNotAName {
        /// The dependency asking.
        dependency: String,
        /// What it asks for.
        feature: String,
    },

    /// A `[workspace.dependencies]` entry is optional.
    #[error(
        "workspace dependency {dependency:?} is optional, which a member says beside \
         `workspace = true`"
    )]
    OptionalWorkspaceDependency {
        /// The shared dependency.
        dependency: String,
    },

    /// More than one target is flagged `default = true`.
    #[error("more than one target is flagged default; at most one may be")]
    MultipleDefaultTargets,

    /// A standard was set on the wrong language field.
    ///
    /// A C standard under `cxx-std`, or a C++ standard under `c-std`.
    #[error("{field} must name a {expected} standard, but {value:?} is a {actual} standard")]
    StandardLanguageMismatch {
        /// The manifest field that was set.
        field: &'static str,
        /// The language the field expects (`C` or `C++`).
        expected: &'static str,
        /// The language the given standard actually belongs to.
        actual: &'static str,
        /// The rejected standard, rendered as its flag token.
        value: String,
    },
}

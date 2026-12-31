//! A value a client sent that the registry does not accept.
//!
//! Every message is safe to answer a client with.

use ccpm_ccpkg::PackageNameError;

/// A refused value.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InputError {
    /// A required text is empty.
    #[error("the {field} is empty")]
    Empty {
        /// What the text is.
        field: &'static str,
    },

    /// A text is longer than its bound.
    #[error("the {field} is longer than {maximum} bytes")]
    TooLong {
        /// What the text is.
        field: &'static str,
        /// The bound, in bytes.
        maximum: usize,
    },

    /// A package name the registry cannot serve.
    #[error(transparent)]
    Name(#[from] PackageNameError),

    /// A version holds a path separator or a control character.
    #[error("the version holds {character:?}")]
    VersionCharacter {
        /// The first refused character.
        character: char,
    },

    /// A publish names one dependency more than once.
    #[error("the dependency {name} is named twice")]
    RepeatedDependency {
        /// The name, as written the second time.
        name: String,
    },

    /// A published version is not a semantic version.
    #[error("the version is not a semantic version")]
    NotSemver(#[source] semver::Error),
}

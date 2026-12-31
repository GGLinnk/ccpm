//! Why words of the command line name no package.

/// A package written without its name or its version.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PackageSpecError {
    /// Nothing comes before the `@`, or nothing is written at all.
    #[error("there is no package name before `@`")]
    NoName,

    /// Nothing comes after the `@`.
    #[error("there is no version after `@`")]
    NoVersion,
}

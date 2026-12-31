//! The bounds of what a client sends.

/// Longest package name, in bytes.
///
/// With the longest version, an archive and its temporary file stay under 255 bytes of file name.
pub(crate) const MAX_NAME_BYTES: usize = 128;

/// Longest version, in bytes.
pub(crate) const MAX_VERSION_BYTES: usize = 64;

/// Longest requirement a dependency is declared with, in bytes.
pub(crate) const MAX_REQUIREMENT_BYTES: usize = 128;

/// The characters a package name takes besides ASCII letters and digits.
pub(crate) const NAME_PUNCTUATION: &[char] = &['@', '.', '_', '+', '-'];

/// The characters a package name cannot start with.
pub(crate) const NAME_RESERVED_STARTS: &[char] = &['.', '-'];

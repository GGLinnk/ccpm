//! The limits of a registry's package names.

/// Longest name, in bytes.
///
/// It leaves room for a version and an extension in the file name of an archive.
pub const MAX_REGISTRY_NAME_BYTES: usize = 128;

/// The characters a name takes besides ASCII letters and digits.
pub(super) const NAME_PUNCTUATION: &[char] = &['@', '.', '_', '+', '-'];

/// The characters a name cannot start with.
pub(super) const NAME_RESERVED_STARTS: &[char] = &['.', '-'];

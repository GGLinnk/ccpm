//! The limits a package name is held to.

/// Longest file name, in bytes, that the file systems of the supported hosts store.
const MAX_FILE_NAME_BYTES: usize = 255;

/// Bytes added around a package name in the longest file name made from it, `lib<name>.members`.
const ARTIFACT_AFFIX_BYTES: usize = "lib".len() + ".members".len();

/// Longest package name, in bytes.
pub(super) const MAX_PACKAGE_NAME_BYTES: usize = MAX_FILE_NAME_BYTES - ARTIFACT_AFFIX_BYTES;

/// The characters Windows refuses in a file name, both path separators among them.
pub(super) const FORBIDDEN_CHARACTERS: &[char] =
    &['/', '\\', '<', '>', ':', '"', '|', '?', '*'];

/// Every character sorting before this one is a control character Windows refuses in a file name.
pub(super) const FIRST_PRINTABLE_CHARACTER: char = ' ';

/// The names Windows keeps for devices, with or without an extension.
pub(super) const WINDOWS_DEVICE_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "COM¹", "COM²", "COM³", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
    "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³",
];

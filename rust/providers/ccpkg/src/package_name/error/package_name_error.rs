//! Why a package name is not one a registry serves.

/// A refused package name.
///
/// Every message is safe to answer a client with.
/// `field` is what the name is in the request, `dependency name` for one.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PackageNameError {
    /// The name is empty.
    #[error("the {field} is empty")]
    Empty {
        /// What the name is.
        field: &'static str,
    },

    /// The name is longer than its bound.
    #[error("the {field} is longer than {maximum} bytes")]
    TooLong {
        /// What the name is.
        field: &'static str,
        /// The bound, in bytes.
        maximum: usize,
    },

    /// The name holds a character outside the grammar.
    #[error("the {field} holds {character:?}; a name takes ASCII letters, digits and @ . _ + -")]
    Character {
        /// What the name is.
        field: &'static str,
        /// The first refused character.
        character: char,
    },

    /// The name starts like a hidden file or a command option.
    #[error("the {field} starts with {character:?}")]
    Start {
        /// What the name is.
        field: &'static str,
        /// The refused first character.
        character: char,
    },

    /// The name ends with a dot, which would name another file on Windows.
    #[error("the {field} ends with a dot, which Windows drops")]
    TrailingDot {
        /// What the name is.
        field: &'static str,
    },

    /// The name stands for a Windows device.
    #[error("the {field} stands for the Windows device {device}")]
    Device {
        /// What the name is.
        field: &'static str,
        /// The device the name stands for.
        device: &'static str,
    },
}

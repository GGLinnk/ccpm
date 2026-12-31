//! A value a client sent that the registry does not accept.
//!
//! Every message is safe to answer a client with.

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

    /// A package name holds a character outside its grammar.
    #[error("the {field} holds {character:?}; a name takes ASCII letters, digits and @ . _ + -")]
    NameCharacter {
        /// What the name is.
        field: &'static str,
        /// The first refused character.
        character: char,
    },

    /// A package name starts like a hidden file or a command option.
    #[error("the {field} starts with {character:?}")]
    NameStart {
        /// What the name is.
        field: &'static str,
        /// The refused first character.
        character: char,
    },

    /// A version holds a path separator or a control character.
    #[error("the version holds {character:?}")]
    VersionCharacter {
        /// The first refused character.
        character: char,
    },

    /// A published version is not a semantic version.
    #[error("the version is not a semantic version")]
    NotSemver(#[source] semver::Error),
}

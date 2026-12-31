//! What adding a version did.

use crate::validate::InputError;

/// The outcome of [`Storage::add_version`].
pub enum AddOutcome {
    /// The version and its archive were added.
    Added,
    /// A record with that version already existed; nothing changed.
    AlreadyPresent,
    /// The package is published under this name with another letter case; nothing changed.
    NameTaken {
        /// The name as published.
        existing: String,
    },
    /// The record cannot be stored; nothing changed.
    Refused(InputError),
}

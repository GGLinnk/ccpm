//! What adding a version did.

/// The outcome of [`Storage::add_version`].
pub enum AddOutcome {
    /// The version and its archive were added.
    Added,
    /// A record with that version already existed; nothing changed.
    AlreadyPresent,
}

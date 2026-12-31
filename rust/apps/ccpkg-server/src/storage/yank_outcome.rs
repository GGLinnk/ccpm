//! What setting a yank flag did.

/// The outcome of [`Storage::set_yank`].
pub enum YankOutcome {
    /// The version's yank flag was set.
    Done,
    /// No such published version exists.
    NotFound,
}

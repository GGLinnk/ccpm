//! Which packages of a project a command names.

/// What a command was asked to operate on, nothing by default.
#[derive(Debug, Clone, Copy, Default)]
pub struct Selection<'a> {
    /// The members named one by one.
    pub packages: &'a [String],
    /// Whether every member is selected.
    pub workspace: bool,
    /// Members left out of the selection.
    pub exclude: &'a [String],
}

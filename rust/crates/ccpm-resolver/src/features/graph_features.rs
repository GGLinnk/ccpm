//! What the features of a resolution are.

use crate::features::ActiveFeatures;

/// The activations a resolution is made under.
///
/// The default locks every feature of the manifest resolved, and requires every locked package.
#[derive(Debug, Clone, Copy, Default)]
pub struct GraphFeatures<'a> {
    /// The activation whose optional dependencies enter the graph, the one a lockfile records.
    ///
    /// None activates every feature of the manifest resolved.
    pub locked: Option<&'a ActiveFeatures>,
    /// The activation of what is going to be built.
    ///
    /// A locked version that nothing of it depends on may be unavailable.
    /// None requires every locked package.
    pub needed: Option<&'a ActiveFeatures>,
}

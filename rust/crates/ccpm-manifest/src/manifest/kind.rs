//! Package kind discriminator.

use serde::{Deserialize, Serialize};

/// Whether a package produces a runnable application or a library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageKind {
    /// A package that builds into a runnable artifact (an NRO on Switch).
    App,
    /// A package that exposes sources or headers for other packages.
    Lib,
}

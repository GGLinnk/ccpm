//! The metadata an artifact embeds.

use serde::{Deserialize, Serialize};

/// Application metadata embedded in a packaged artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMetadata {
    /// Application title.
    pub title: String,
    /// Application author.
    pub author: String,
    /// Application version string.
    pub version: String,
}

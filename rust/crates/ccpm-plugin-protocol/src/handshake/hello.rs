//! The host's opening message.

use ccpm_logging::LogSettings;
use serde::{Deserialize, Serialize};

/// The host's opening message: the protocol version it speaks, and what it asks of the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The protocol version the host speaks.
    pub protocol_version: u32,
    /// The log settings of the host, which a plugin takes where it has none of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<LogSettings>,
}

//! The host's opening message.

use serde::{Deserialize, Serialize};

/// The host's opening message: the protocol version it speaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The protocol version the host speaks.
    pub protocol_version: u32,
}

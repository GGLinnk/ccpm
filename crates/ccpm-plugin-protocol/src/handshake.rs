//! The handshake that opens every host/plugin session.

use ccpm_core::Target;
use serde::{Deserialize, Serialize};

use crate::capability::Capability;
use crate::error::{Error, Result};

/// The host's opening message: the protocol version it speaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The protocol version the host speaks.
    pub protocol_version: u32,
}

/// The plugin's reply: its identity, targets, and offered capabilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ready {
    /// The protocol version the plugin speaks.
    pub protocol_version: u32,
    /// The plugin name.
    pub name: String,
    /// The plugin version.
    pub version: String,
    /// The build targets the plugin provides.
    pub targets: Vec<Target>,
    /// The backend capabilities the plugin implements.
    pub capabilities: Vec<Capability>,
}

/// Verify a plugin's protocol version is compatible with the host's.
pub fn check_version(host: u32, plugin: u32) -> Result<()> {
    if host == plugin {
        Ok(())
    } else {
        Err(Error::VersionMismatch { host, plugin })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PROTOCOL_VERSION;
    use crate::frame::{read_message, write_message};

    #[test]
    fn ready_survives_a_frame_round_trip() {
        let ready = Ready {
            protocol_version: PROTOCOL_VERSION,
            name: "dkpm".to_owned(),
            version: "0.1.0".to_owned(),
            targets: vec![Target::new("switch").unwrap()],
            capabilities: vec![Capability::Build, Capability::Packaging],
        };
        let mut buffer = Vec::new();
        write_message(&mut buffer, &ready).unwrap();

        let mut cursor = buffer.as_slice();
        let read: Ready = read_message(&mut cursor).unwrap();
        assert_eq!(read, ready);
    }

    #[test]
    fn check_version_accepts_a_match_and_rejects_a_mismatch() {
        assert!(check_version(1, 1).is_ok());
        assert!(matches!(
            check_version(1, 2),
            Err(Error::VersionMismatch { host: 1, plugin: 2 }),
        ));
    }
}

//! The protocol version the two ends must share.

use crate::error::{Error, Result};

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

    #[test]
    fn check_version_accepts_a_match_and_rejects_a_mismatch() {
        assert!(check_version(1, 1).is_ok());
        assert!(matches!(
            check_version(1, 2),
            Err(Error::VersionMismatch { host: 1, plugin: 2 }),
        ));
    }
}

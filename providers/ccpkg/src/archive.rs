//! Package-archive integrity checks.

use std::fmt::Write;

use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// Verify that `bytes` hash to the `expected` hex-encoded SHA-256 checksum the
/// index recorded for `package` `version`.
pub(crate) fn verify_sha256(
    bytes: &[u8],
    expected: &str,
    package: &str,
    version: &str,
) -> Result<()> {
    let computed = hex_digest(bytes);
    if computed.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Error::ChecksumMismatch {
            package: package.to_owned(),
            version: version.to_owned(),
            expected: expected.to_owned(),
            computed,
        })
    }
}

/// The lowercase hex SHA-256 digest of a byte slice.
fn hex_digest(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_matching_checksum() {
        // SHA-256 of the empty input.
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(verify_sha256(&[], empty, "switch-glm", "1.0.0").is_ok());
    }

    #[test]
    fn rejects_a_mismatching_checksum() {
        assert!(matches!(
            verify_sha256(b"data", &"0".repeat(64), "switch-glm", "1.0.0"),
            Err(Error::ChecksumMismatch { .. }),
        ));
    }
}

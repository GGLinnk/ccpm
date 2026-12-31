//! Package-archive integrity checks.

use crate::error::{Error, Result};

/// Verify that `bytes` hash to the `expected` hex-encoded SHA-256 checksum the
/// index recorded for `package` `version`.
pub(crate) fn verify_sha256(
    bytes: &[u8],
    expected: &str,
    package: &str,
    version: &str,
) -> Result<()> {
    ccpm_checksum::verify_sha256(bytes, expected).map_err(|mismatch| Error::ChecksumMismatch {
        package: package.to_owned(),
        version: version.to_owned(),
        expected: mismatch.expected,
        computed: mismatch.computed,
    })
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

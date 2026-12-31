//! SHA-256 digests, written in hexadecimal.

use sha2::{Digest, Sha256};

use crate::error::Sha256Mismatch;

/// The lowercase hexadecimal SHA-256 digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}

/// Check that `bytes` hash to `expected`, a hexadecimal SHA-256 digest of either letter case.
///
/// # Errors
///
/// [`Sha256Mismatch`] when they hash to another digest.
pub fn verify_sha256(bytes: &[u8], expected: &str) -> Result<(), Sha256Mismatch> {
    let computed = sha256_hex(bytes);
    if computed.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Sha256Mismatch {
            expected: expected.to_owned(),
            computed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The digest of "abc" that FIPS 180-2 publishes as its first example.
    const ABC_DIGEST: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn writes_the_published_digest_in_lowercase() {
        assert_eq!(sha256_hex(b"abc"), ABC_DIGEST);
    }

    #[test]
    fn accepts_the_expected_digest_in_either_case() {
        assert!(verify_sha256(b"abc", ABC_DIGEST).is_ok());
        assert!(verify_sha256(b"abc", &ABC_DIGEST.to_ascii_uppercase()).is_ok());
    }

    #[test]
    fn a_mismatch_carries_both_digests() {
        let expected = "0".repeat(ABC_DIGEST.len());

        let mismatch = verify_sha256(b"abc", &expected).unwrap_err();

        assert_eq!(mismatch.expected, expected);
        assert_eq!(mismatch.computed, ABC_DIGEST);
    }
}

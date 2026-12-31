//! Bytes that do not have the digest they were expected to have.

/// A failed SHA-256 verification.
#[derive(Debug, thiserror::Error)]
#[error("expected the SHA-256 digest {expected}, computed {computed}")]
pub struct Sha256Mismatch {
    /// The digest the bytes should have, as it was given.
    pub expected: String,
    /// The digest the bytes have, in lowercase hexadecimal.
    pub computed: String,
}

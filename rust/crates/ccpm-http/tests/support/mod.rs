//! In-memory TLS handshakes against the certificates of `tests/fixtures`.
//!
//! The certificates were made with `openssl`, valid for a hundred years, for `localhost`.
//! `root` is RSA-2048 and signs the leaves named after their key.
//! `weak-root` is RSA-1024 and signs `under-weak-root`, an RSA-2048 leaf.

mod handshake;
mod identity;
mod sha256_signing;

pub use handshake::handshake;
pub use identity::{ECDSA_P256, RSA_1024, RSA_2048, RSA_4096, UNDER_WEAK_ROOT};

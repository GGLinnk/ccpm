//! The checksums ccpm computes and verifies.

#![forbid(unsafe_code)]

mod error;
mod sha256;

pub use error::Sha256Mismatch;
pub use sha256::{sha256_hex, verify_sha256};

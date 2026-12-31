//! A server key held to SHA-256.

use std::sync::Arc;

use rustls::sign::{Signer, SigningKey};
use rustls::{SignatureAlgorithm, SignatureScheme};

/// A server key that never signs with more than SHA-256.
///
/// An RSA-PSS signature with SHA-512 does not fit in the 1024-bit key a client must refuse.
#[derive(Debug)]
pub(super) struct Sha256Signing(pub(super) Arc<dyn SigningKey>);

impl SigningKey for Sha256Signing {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        let fitting: Vec<SignatureScheme> = offered
            .iter()
            .copied()
            .filter(|scheme| {
                !matches!(
                    scheme,
                    SignatureScheme::RSA_PKCS1_SHA384
                        | SignatureScheme::RSA_PKCS1_SHA512
                        | SignatureScheme::RSA_PSS_SHA384
                        | SignatureScheme::RSA_PSS_SHA512,
                )
            })
            .collect();
        self.0.choose_scheme(&fitting)
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        self.0.algorithm()
    }
}

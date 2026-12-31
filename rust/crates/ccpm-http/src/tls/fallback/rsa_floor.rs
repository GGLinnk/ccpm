//! Signature verification that refuses short RSA keys.

use pkcs1::RsaPublicKeyRef;
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{
    AlgorithmIdentifier, InvalidSignature, SignatureVerificationAlgorithm, alg_id,
};

use crate::defaults::MINIMUM_RSA_MODULUS_BITS;

/// Wrap every algorithm so that an RSA key under the floor verifies nothing.
///
/// Both certificate chains and handshake signatures are verified through these.
pub(super) fn require_minimum_modulus(
    algorithms: WebPkiSupportedAlgorithms,
) -> WebPkiSupportedAlgorithms {
    let all = wrap(algorithms.all);
    let mapping = algorithms
        .mapping
        .iter()
        .map(|&(scheme, candidates)| (scheme, wrap(candidates)))
        .collect::<Vec<_>>()
        .leak();
    WebPkiSupportedAlgorithms { all, mapping }
}

/// The same algorithms, each behind the floor, for the life of the process.
fn wrap(
    algorithms: &[&'static dyn SignatureVerificationAlgorithm],
) -> &'static [&'static dyn SignatureVerificationAlgorithm] {
    algorithms
        .iter()
        .map(|&algorithm| {
            let wrapped: &'static dyn SignatureVerificationAlgorithm =
                Box::leak(Box::new(FlooredAlgorithm(algorithm)));
            wrapped
        })
        .collect::<Vec<_>>()
        .leak()
}

/// An algorithm that refuses an RSA key under the floor.
#[derive(Debug)]
struct FlooredAlgorithm(&'static dyn SignatureVerificationAlgorithm);

impl SignatureVerificationAlgorithm for FlooredAlgorithm {
    fn verify_signature(
        &self,
        public_key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), InvalidSignature> {
        if self.0.public_key_alg_id() == alg_id::RSA_ENCRYPTION && !meets_floor(public_key) {
            return Err(InvalidSignature);
        }
        self.0.verify_signature(public_key, message, signature)
    }

    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        self.0.public_key_alg_id()
    }

    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        self.0.signature_alg_id()
    }
}

/// Whether a PKCS#1 `RSAPublicKey` holds a modulus of at least the floor.
///
/// A key that does not parse does not meet it.
fn meets_floor(public_key: &[u8]) -> bool {
    let Ok(key) = RsaPublicKeyRef::try_from(public_key) else {
        return false;
    };
    let modulus = key.modulus.as_bytes();
    modulus.first().is_some_and(|most_significant| {
        let unused_bits = most_significant.leading_zeros() as usize;
        modulus.len() * u8::BITS as usize - unused_bits >= MINIMUM_RSA_MODULUS_BITS
    })
}

#[cfg(test)]
mod tests {
    use pkcs1::UintRef;
    use pkcs1::der::Encode;

    use super::*;

    /// A DER public key whose modulus starts with `first` and spans `length` bytes.
    fn public_key(first: u8, length: usize) -> Vec<u8> {
        let mut modulus = vec![0xff; length];
        modulus[0] = first;
        RsaPublicKeyRef {
            modulus: UintRef::new(&modulus).unwrap(),
            public_exponent: UintRef::new(&[1, 0, 1]).unwrap(),
        }
        .to_der()
        .unwrap()
    }

    #[test]
    fn accepts_a_modulus_of_2048_bits_or_more() {
        assert!(meets_floor(&public_key(0x80, 256)));
        assert!(meets_floor(&public_key(0x80, 512)));
    }

    #[test]
    fn refuses_a_modulus_one_bit_short() {
        assert!(!meets_floor(&public_key(0x7f, 256)));
        assert!(!meets_floor(&public_key(0x80, 128)));
    }

    #[test]
    fn refuses_a_key_that_does_not_parse() {
        assert!(!meets_floor(b"not a key"));
    }
}

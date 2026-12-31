//! What each provider accepts and refuses from a server.
//!
//! The fallback is driven on every machine, graviola on those that select it.

mod support;

use rustls::crypto::{ActiveKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup};
use rustls::version::{TLS12, TLS13};
use rustls::{CertificateError, Error, NamedGroup, PeerMisbehaved, SupportedProtocolVersion};

use ccpm_http::{FallbackReason, TlsSelection};
use support::{ECDSA_P256, RSA_1024, RSA_2048, RSA_4096, UNDER_WEAK_ROOT, handshake};

const VERSIONS: [&SupportedProtocolVersion; 2] = [&TLS12, &TLS13];

/// The selections this machine can run: the fallback, and graviola when it serves.
fn selections() -> Vec<TlsSelection> {
    let mut selections = vec![TlsSelection::RustCrypto(FallbackReason::RejectedByGraviola)];
    let detected = TlsSelection::detect();
    if !matches!(detected, TlsSelection::RustCrypto(_)) {
        selections.push(detected);
    }
    selections
}

/// An unrestricted server, so that it can present what a client must refuse.
fn server() -> CryptoProvider {
    rustls_rustcrypto::provider()
}

#[test]
fn accepts_ordinary_certificates_on_both_versions() {
    for selection in selections() {
        for version in VERSIONS {
            for identity in [RSA_2048, RSA_4096, ECDSA_P256] {
                let outcome = handshake(selection.crypto_provider(), server(), version, &identity);
                assert_eq!(outcome, Ok(()), "{selection:?} {version:?}");
            }
        }
    }
}

#[test]
fn refuses_an_rsa_key_under_2048_bits() {
    for selection in selections() {
        for version in VERSIONS {
            for identity in [RSA_1024, UNDER_WEAK_ROOT] {
                let outcome = handshake(selection.crypto_provider(), server(), version, &identity);
                assert!(
                    matches!(
                        outcome,
                        Err(Error::InvalidCertificate(CertificateError::BadSignature)),
                    ),
                    "{selection:?} {version:?}: {outcome:?}",
                );
            }
        }
    }
}

/// A server key share of a chosen X25519 point.
#[derive(Debug)]
struct ChosenPoint([u8; 32]);

impl SupportedKxGroup for ChosenPoint {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        Ok(Box::new(ChosenPoint(self.0)))
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

impl ActiveKeyExchange for ChosenPoint {
    fn complete(self: Box<Self>, _peer_pub_key: &[u8]) -> Result<SharedSecret, Error> {
        // Never compared: the client must abort on the key share alone.
        Ok(SharedSecret::from(vec![1; 32]))
    }

    fn pub_key(&self) -> &[u8] {
        &self.0
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

#[test]
fn refuses_a_low_order_key_share_on_both_versions() {
    let mut one = [0; 32];
    one[0] = 1;
    let mut minus_one = [0xff; 32];
    minus_one[0] = 0xec;
    minus_one[31] = 0x7f;
    for point in [[0; 32], one, minus_one] {
        let group: &'static ChosenPoint = Box::leak(Box::new(ChosenPoint(point)));
        for selection in selections() {
            for version in VERSIONS {
                let mut hostile = server();
                hostile.kx_groups = vec![group];
                let outcome = handshake(selection.crypto_provider(), hostile, version, &RSA_2048);
                assert!(
                    matches!(
                        outcome,
                        Err(Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare)),
                    ),
                    "{selection:?} {version:?} {point:?}: {outcome:?}",
                );
            }
        }
    }
}

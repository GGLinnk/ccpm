//! The cipher suites of the fallback and their record limits.

use rustls::crypto::CipherSuiteCommon;
use rustls::{CipherSuite, SupportedCipherSuite, Tls12CipherSuite, Tls13CipherSuite};

use crate::defaults::{AES_GCM_RECORD_LIMIT, TLS13_AES_256_GCM_RECORD_LIMIT};

/// The allowed suites among `suites`, each with its record limit.
///
/// TLS 1.2 ChaCha20 is left out: its decryption underflows on a record shorter than the tag.
pub(super) fn restrict(suites: &[SupportedCipherSuite]) -> Vec<SupportedCipherSuite> {
    suites
        .iter()
        .filter_map(|suite| match *suite {
            SupportedCipherSuite::Tls13(tls13) => {
                record_limit(tls13.common.suite).map(|limit| with_tls13_limit(tls13, limit))
            }
            SupportedCipherSuite::Tls12(tls12) => {
                record_limit(tls12.common.suite).map(|limit| with_tls12_limit(tls12, limit))
            }
        })
        .collect()
}

/// The records one key of `suite` may encrypt, or `None` for a suite that is not offered.
fn record_limit(suite: CipherSuite) -> Option<u64> {
    match suite {
        CipherSuite::TLS13_AES_128_GCM_SHA256
        | CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256
        | CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384
        | CipherSuite::TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
        | CipherSuite::TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384 => Some(AES_GCM_RECORD_LIMIT),
        CipherSuite::TLS13_AES_256_GCM_SHA384 => Some(TLS13_AES_256_GCM_RECORD_LIMIT),
        // No practical limit applies to ChaCha20-Poly1305.
        CipherSuite::TLS13_CHACHA20_POLY1305_SHA256 => Some(u64::MAX),
        _ => None,
    }
}

/// `suite` with another record limit, for the life of the process.
fn with_tls13_limit(suite: &'static Tls13CipherSuite, limit: u64) -> SupportedCipherSuite {
    SupportedCipherSuite::Tls13(Box::leak(Box::new(Tls13CipherSuite {
        common: with_limit(&suite.common, limit),
        hkdf_provider: suite.hkdf_provider,
        aead_alg: suite.aead_alg,
        quic: suite.quic,
    })))
}

/// `suite` with another record limit, for the life of the process.
fn with_tls12_limit(suite: &'static Tls12CipherSuite, limit: u64) -> SupportedCipherSuite {
    SupportedCipherSuite::Tls12(Box::leak(Box::new(Tls12CipherSuite {
        common: with_limit(&suite.common, limit),
        prf_provider: suite.prf_provider,
        kx: suite.kx,
        sign: suite.sign,
        aead_alg: suite.aead_alg,
    })))
}

/// The common fields of a suite with another record limit.
fn with_limit(common: &CipherSuiteCommon, limit: u64) -> CipherSuiteCommon {
    CipherSuiteCommon {
        suite: common.suite,
        hash_provider: common.hash_provider,
        confidentiality_limit: limit,
    }
}

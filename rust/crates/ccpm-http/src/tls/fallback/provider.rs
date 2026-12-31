//! The restricted fallback provider.

use std::sync::LazyLock;

use rustls::crypto::CryptoProvider;

use crate::tls::fallback::{contributory, rsa_floor, suites};

/// The provider, composed once since its parts must live as long as the process.
static FALLBACK: LazyLock<CryptoProvider> = LazyLock::new(|| {
    let mut provider = rustls_rustcrypto::provider();
    provider.cipher_suites = suites::restrict(&provider.cipher_suites);
    provider.kx_groups = contributory::require_contributory(&provider.kx_groups);
    provider.signature_verification_algorithms =
        rsa_floor::require_minimum_modulus(provider.signature_verification_algorithms);
    provider
});

/// rustls-rustcrypto with contributory key exchange, an RSA floor and record limits.
pub(in crate::tls) fn provider() -> CryptoProvider {
    FALLBACK.clone()
}

#[cfg(test)]
mod tests {
    use rustls::{CipherSuite, SupportedCipherSuite};

    use super::*;

    /// The suites of the composed fallback with their limits.
    fn limits() -> Vec<(CipherSuite, u64)> {
        provider()
            .cipher_suites
            .iter()
            .map(|suite| {
                let limit = match suite {
                    SupportedCipherSuite::Tls13(tls13) => tls13.common.confidentiality_limit,
                    SupportedCipherSuite::Tls12(tls12) => tls12.common.confidentiality_limit,
                };
                (suite.suite(), limit)
            })
            .collect()
    }

    #[test]
    fn every_aes_gcm_suite_has_its_record_limit() {
        let mut limited = limits();
        limited.retain(|&(suite, _)| suite.as_str().is_some_and(|name| name.contains("GCM")));
        assert_eq!(limited.len(), 6, "{limited:?}");
        for (suite, limit) in limited {
            let expected = if suite == CipherSuite::TLS13_AES_256_GCM_SHA384 {
                1 << 23
            } else {
                1 << 24
            };
            assert_eq!(limit, expected, "{suite:?}");
        }
    }

    #[test]
    fn offers_chacha20_on_tls_1_3_only() {
        let chacha: Vec<CipherSuite> = limits()
            .into_iter()
            .map(|(suite, _)| suite)
            .filter(|suite| suite.as_str().is_some_and(|name| name.contains("CHACHA20")))
            .collect();
        assert_eq!(chacha, [CipherSuite::TLS13_CHACHA20_POLY1305_SHA256]);
    }
}

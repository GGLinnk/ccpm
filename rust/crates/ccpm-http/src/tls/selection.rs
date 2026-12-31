//! Which cryptography provider serves a machine.

use rustls::crypto::CryptoProvider;

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use crate::tls::constants::REQUIRED_CPU_FEATURES;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use crate::tls::cpu_feature::CpuFeature;
use crate::tls::fallback;
use crate::tls::fallback_reason::FallbackReason;

/// The cryptography provider of TLS connections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TlsSelection {
    /// graviola, on the CPUs that run every instruction it executes.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    Graviola,
    /// rustls-rustcrypto with the checks it does not make itself.
    RustCrypto(FallbackReason),
}

impl TlsSelection {
    /// The provider for the running CPU.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    pub fn detect() -> Self {
        Self::choose(CpuFeature::is_detected, graviola::util::is_cpu_supported)
    }

    /// The provider for the running CPU.
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    pub fn detect() -> Self {
        Self::RustCrypto(FallbackReason::UnsupportedArchitecture)
    }

    /// graviola when the CPU reports every required feature and graviola accepts it.
    ///
    /// graviola's own test runs only once every listed feature is present.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    fn choose(
        is_detected: impl Fn(CpuFeature) -> bool,
        graviola_accepts: impl FnOnce() -> bool,
    ) -> Self {
        let missing: Vec<CpuFeature> = REQUIRED_CPU_FEATURES
            .iter()
            .copied()
            .filter(|&feature| !is_detected(feature))
            .collect();
        if !missing.is_empty() {
            Self::RustCrypto(FallbackReason::MissingCpuFeatures(missing))
        } else if !graviola_accepts() {
            Self::RustCrypto(FallbackReason::RejectedByGraviola)
        } else {
            Self::Graviola
        }
    }

    /// The rustls provider the selection stands for.
    pub fn crypto_provider(&self) -> CryptoProvider {
        match self {
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            Self::Graviola => rustls_graviola::default_provider(),
            Self::RustCrypto(_) => fallback::provider(),
        }
    }

    /// Report the selection, as a warning when the fallback serves.
    pub(crate) fn log(&self) {
        match self {
            #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
            Self::Graviola => tracing::info!("TLS provider: graviola"),
            Self::RustCrypto(reason) => {
                tracing::warn!(%reason, "TLS provider: the rustls-rustcrypto fallback");
            }
        }
    }
}

#[cfg(all(test, any(target_arch = "x86_64", target_arch = "aarch64")))]
mod tests {
    use super::*;

    #[test]
    fn a_complete_cpu_takes_graviola() {
        assert_eq!(
            TlsSelection::choose(|_| true, || true),
            TlsSelection::Graviola,
        );
    }

    #[test]
    fn each_required_feature_alone_sends_to_the_fallback_without_asking_graviola() {
        for &absent in REQUIRED_CPU_FEATURES {
            let selection = TlsSelection::choose(
                |feature| feature != absent,
                || panic!("graviola was asked about a CPU lacking {absent}"),
            );
            assert_eq!(
                selection,
                TlsSelection::RustCrypto(FallbackReason::MissingCpuFeatures(vec![absent])),
            );
        }
    }

    #[test]
    fn a_cpu_graviola_refuses_takes_the_fallback() {
        assert_eq!(
            TlsSelection::choose(|_| true, || false),
            TlsSelection::RustCrypto(FallbackReason::RejectedByGraviola),
        );
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn requires_the_features_graviola_leaves_untested() {
        for untested in [
            CpuFeature::Bmi2,
            CpuFeature::Popcnt,
            CpuFeature::Ssse3,
            CpuFeature::Sse41,
        ] {
            assert!(REQUIRED_CPU_FEATURES.contains(&untested), "{untested}");
        }
    }
}

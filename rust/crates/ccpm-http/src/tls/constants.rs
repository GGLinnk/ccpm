//! The constants of the TLS selection.

use crate::tls::cpu_feature::CpuFeature;

/// The features graviola needs on this architecture.
#[cfg(target_arch = "x86_64")]
pub(super) const REQUIRED_CPU_FEATURES: &[CpuFeature] = &[
    CpuFeature::Adx,
    CpuFeature::Aes,
    CpuFeature::Avx,
    CpuFeature::Avx2,
    CpuFeature::Bmi1,
    CpuFeature::Bmi2,
    CpuFeature::Pclmulqdq,
    CpuFeature::Popcnt,
    CpuFeature::Ssse3,
    CpuFeature::Sse41,
];

/// The features graviola needs on this architecture.
#[cfg(target_arch = "aarch64")]
pub(super) const REQUIRED_CPU_FEATURES: &[CpuFeature] = &[
    CpuFeature::Aes,
    CpuFeature::Neon,
    CpuFeature::Pmull,
    CpuFeature::Sha2,
];

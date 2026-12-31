//! The CPU features graviola executes.

use std::fmt;

/// A CPU feature whose absence makes graviola execute an illegal instruction.
///
/// `graviola::util::is_cpu_supported` does not test all of them on x86_64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CpuFeature {
    /// Multi-precision add with carry.
    Adx,
    /// AES rounds.
    Aes,
    /// Advanced vector extensions.
    Avx,
    /// Advanced vector extensions 2.
    Avx2,
    /// Bit manipulation set 1.
    Bmi1,
    /// Bit manipulation set 2.
    Bmi2,
    /// Arm vector instructions.
    Neon,
    /// Carry-less multiplication on x86.
    Pclmulqdq,
    /// Carry-less multiplication on Arm.
    Pmull,
    /// Population count.
    Popcnt,
    /// SHA-256 rounds on Arm.
    Sha2,
    /// Supplemental streaming SIMD extensions 3.
    Ssse3,
    /// Streaming SIMD extensions 4.1.
    Sse41,
}

impl CpuFeature {
    /// The features graviola needs on this architecture.
    #[cfg(target_arch = "x86_64")]
    pub const REQUIRED: &'static [CpuFeature] = &[
        Self::Adx,
        Self::Aes,
        Self::Avx,
        Self::Avx2,
        Self::Bmi1,
        Self::Bmi2,
        Self::Pclmulqdq,
        Self::Popcnt,
        Self::Ssse3,
        Self::Sse41,
    ];

    /// The features graviola needs on this architecture.
    #[cfg(target_arch = "aarch64")]
    pub const REQUIRED: &'static [CpuFeature] = &[Self::Aes, Self::Neon, Self::Pmull, Self::Sha2];

    /// The name the architecture manuals and compilers give the feature.
    pub fn name(self) -> &'static str {
        match self {
            Self::Adx => "adx",
            Self::Aes => "aes",
            Self::Avx => "avx",
            Self::Avx2 => "avx2",
            Self::Bmi1 => "bmi1",
            Self::Bmi2 => "bmi2",
            Self::Neon => "neon",
            Self::Pclmulqdq => "pclmulqdq",
            Self::Pmull => "pmull",
            Self::Popcnt => "popcnt",
            Self::Sha2 => "sha2",
            Self::Ssse3 => "ssse3",
            Self::Sse41 => "sse4.1",
        }
    }

    /// Whether the running CPU reports the feature.
    #[cfg(target_arch = "x86_64")]
    pub(super) fn is_detected(self) -> bool {
        match self {
            Self::Adx => std::arch::is_x86_feature_detected!("adx"),
            Self::Aes => std::arch::is_x86_feature_detected!("aes"),
            Self::Avx => std::arch::is_x86_feature_detected!("avx"),
            Self::Avx2 => std::arch::is_x86_feature_detected!("avx2"),
            Self::Bmi1 => std::arch::is_x86_feature_detected!("bmi1"),
            Self::Bmi2 => std::arch::is_x86_feature_detected!("bmi2"),
            Self::Pclmulqdq => std::arch::is_x86_feature_detected!("pclmulqdq"),
            Self::Popcnt => std::arch::is_x86_feature_detected!("popcnt"),
            Self::Ssse3 => std::arch::is_x86_feature_detected!("ssse3"),
            Self::Sse41 => std::arch::is_x86_feature_detected!("sse4.1"),
            Self::Neon | Self::Pmull | Self::Sha2 => false,
        }
    }

    /// Whether the running CPU reports the feature.
    #[cfg(target_arch = "aarch64")]
    pub(super) fn is_detected(self) -> bool {
        match self {
            Self::Aes => std::arch::is_aarch64_feature_detected!("aes"),
            Self::Neon => std::arch::is_aarch64_feature_detected!("neon"),
            Self::Pmull => std::arch::is_aarch64_feature_detected!("pmull"),
            Self::Sha2 => std::arch::is_aarch64_feature_detected!("sha2"),
            Self::Adx
            | Self::Avx
            | Self::Avx2
            | Self::Bmi1
            | Self::Bmi2
            | Self::Pclmulqdq
            | Self::Popcnt
            | Self::Ssse3
            | Self::Sse41 => false,
        }
    }
}

impl fmt::Display for CpuFeature {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

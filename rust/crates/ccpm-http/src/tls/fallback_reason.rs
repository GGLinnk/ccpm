//! Why graviola does not serve a machine.

use std::fmt;

use crate::tls::cpu_feature::CpuFeature;

/// Why the rustls-rustcrypto fallback serves instead of graviola.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FallbackReason {
    /// The CPU does not report these features.
    MissingCpuFeatures(Vec<CpuFeature>),
    /// graviola's own test refuses the CPU although it reports every listed feature.
    RejectedByGraviola,
    /// graviola has no implementation for the target architecture.
    UnsupportedArchitecture,
}

impl fmt::Display for FallbackReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCpuFeatures(missing) => {
                let names: Vec<&str> = missing.iter().map(|feature| feature.name()).collect();
                write!(formatter, "this CPU lacks {}", names.join(", "))
            }
            Self::RejectedByGraviola => formatter.write_str("graviola refuses this CPU"),
            Self::UnsupportedArchitecture => {
                formatter.write_str("graviola does not support this architecture")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_every_missing_feature() {
        let reason = FallbackReason::MissingCpuFeatures(vec![CpuFeature::Adx, CpuFeature::Sse41]);
        assert_eq!(reason.to_string(), "this CPU lacks adx, sse4.1");
    }
}

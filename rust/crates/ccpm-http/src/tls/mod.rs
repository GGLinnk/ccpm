//! The choice of the TLS cryptography provider.

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
mod constants;
mod cpu_feature;
mod fallback;
mod fallback_reason;
mod selection;

pub use cpu_feature::CpuFeature;
pub use fallback_reason::FallbackReason;
pub use selection::TlsSelection;

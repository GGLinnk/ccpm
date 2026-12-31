//! The constants of the Switch preset.

/// Tool-name prefix for the devkitA64 (aarch64) cross toolchain.
pub(crate) const TOOL_PREFIX: &str = "aarch64-none-elf-";

/// Architecture flags every Switch translation unit is compiled with.
pub(crate) const SWITCH_ARCH_FLAGS: &[&str] = &[
    "-march=armv8-a+crc+crypto",
    "-mtune=cortex-a57",
    "-mtp=soft",
    "-fPIE",
];

/// Preprocessor defines mandated by the Switch target.
pub(crate) const SWITCH_TARGET_DEFINES: &[&str] = &["__SWITCH__"];

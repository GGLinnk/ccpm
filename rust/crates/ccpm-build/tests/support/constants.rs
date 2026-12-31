//! The values the mocks and the tests agree on.

/// A source line that makes the mock compiler reject its unit.
pub const COMPILE_ERROR: &str = "#error";

/// The system include directory the mock toolchain reports.
pub const SYSTEM_INCLUDE: &str = "sysroot/include";

/// What an interrupted mock tool leaves in its output.
pub const PARTIAL_OUTPUT: &str = "partial";

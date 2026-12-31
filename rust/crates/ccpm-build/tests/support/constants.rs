//! The values the mocks and the tests agree on.

/// A source line that makes the mock compiler reject its unit.
pub const COMPILE_ERROR: &str = "#error";

/// The system include directory the mock toolchain reports.
pub const SYSTEM_INCLUDE: &str = "sysroot/include";

/// What an interrupted mock tool leaves in its output.
pub const PARTIAL_OUTPUT: &str = "partial";

/// The version the mock package backend offers until a test moves it.
pub const FIRST_VERSION: &str = "0.5.0-1";

/// The registry packages the mock package backend resolves.
pub const REGISTRY_PACKAGES: [&str; 3] = ["switch-curl", "switch-deko3d", "switch-zlib"];

/// A source line that makes the mock compiler report a warning.
pub const COMPILE_WARNING: &str = "#warning";

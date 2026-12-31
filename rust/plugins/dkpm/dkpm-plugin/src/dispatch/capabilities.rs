//! What a request can be dispatched to.

use ccpm_backend::PackageBackend;

use crate::dispatch::ToolchainCapabilities;

/// Borrowed references to the capabilities a request can be dispatched to.
///
/// The package backend is always present; the toolchain-dependent capabilities
/// are absent until a devkitPro toolchain has been installed.
pub(crate) struct Capabilities<'a> {
    pub(crate) package: &'a dyn PackageBackend,
    pub(crate) toolchain: Option<ToolchainCapabilities<'a>>,
}
